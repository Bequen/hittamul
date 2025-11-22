use jsonpath_rust::query::state::{Data, State};
use jsonpath_rust::query::{js_path_process, Query as JsonQuery};
use jsonpath_rust::JsonPath;
use roxmltree::Node;
use std::rc::Rc;
use std::time::UNIX_EPOCH;
use regex::Regex;

use crate::data::query::Query;
use crate::data::data_source::DataSource;
use crate::data::json_data_source::JsonDataSource;

mod data;
mod data_context;

struct DataContext {
    bindings: serde_json::Value,
    hidden: HashMap<String, VecDeque<serde_json::Value>>
}

struct LetGuard<'a> {
    env: &'a mut DataContext,
    key: String,
    value: Option<serde_json::Value>
}

impl<'a> Drop for LetGuard<'a> {
    fn drop(&mut self) {
        if let Some(value) = &self.value {
            self.env.unbind(&self.key);
            self.env.let_bind(&self.key, value.clone());
        }
    }
}

impl DataContext {
    fn new() -> Self {
        Self {
            bindings: serde_json::Value::Object(serde_json::Map::new()),
            hidden: HashMap::new()
        }
    }

    fn query(&self, query: &Query) -> Option<serde_json::Value> {
        match query.query.process(State::root(&self.bindings)).data {
            Data::Ref(p) => Some(p.inner.clone()),
            Data::Refs(refs) => Some(serde_json::Value::Array(refs.into_iter().map(|r| r.inner.clone()).collect())),
            Data::Value(v) => Some(v.into()),
            Data::Nothing => None,
        }
    }

    pub fn unbind(&mut self, key: &str) {
        if let Some(obj) = self.bindings.as_object_mut() {
            obj.remove(key);
            
            if let Some(queue) = self.hidden.get_mut(key) {
                if let Some(value) = queue.pop_front() {
                    obj.insert(String::from(key), value);
                }
            }
        }
    }

    pub fn let_bind<'a>(&'a mut self, key: &str, value: serde_json::Value) {
        let mut prev_value: Option<serde_json::Value> = None;
        if let Some(obj) = self.bindings.as_object_mut() {
            if let Some(prev) = obj.get(key) {
                if !self.hidden.contains_key(key) {
                    self.hidden.insert(key.to_string(), VecDeque::default());
                }

                self.hidden.get_mut(key).unwrap().push_front(prev.clone());
            }

            obj.insert(String::from(key), value);
        }

        // LetGuard {
        //     env: self,
        //     key: String::from(key),
        //     value: None
        // }
    }

    pub fn get_value(&self, value: &str) -> Option<serde_json::Value> {
        let regex = Regex::new(r"(\{\{([^}]*)}\})")
            .expect("Invalid data substitution regex");

        if regex.is_match(value) {
            let path = regex.captures(value).unwrap().get(2).unwrap().as_str();
            return self.query(&Query::from_json_path(path));
        }

        None
    }

    pub fn substitute(&self, content: &str) -> String {
        let regex = Regex::new(r"(\{\{([^}]*)}\})")
            .expect("Invalid data substitution regex");

        return replace_all(
            &regex,
            content,
            |caps: &regex::Captures| -> Result<String, &'static str> {
                let path = caps.get(2)
                    .expect("Invalid data substitution regex")
                    .as_str();

                let result = self.query(&Query::from_json_path(path));
                if let Some(val) = result {
                    // if let Some(value) = val.value(None) {
                        return Ok(val.to_string()
                            .trim_matches('"')
                            .to_string());
                    //}
                }

                // return empty string
                return Ok(String::new());
                // return Ok(caps.get(0).unwrap().as_str().to_string());
            },
        ).expect("Failed to substitute data");
    }
}

fn replace_all<E>(
    re: &Regex,
    haystack: &str,
    replacement: impl Fn(&regex::Captures) -> Result<String, E>,
) -> Result<String, E> {
    let mut new = String::with_capacity(haystack.len());
    let mut last_match = 0;
    for caps in re.captures_iter(haystack) {
        let m = caps.get(1).unwrap();
        new.push_str(&haystack[last_match..m.start()]);
        new.push_str(&replacement(&caps)?);
        last_match = m.end();
    }
    new.push_str(&haystack[last_match..]);
    Ok(new)
}


struct HittamulTraveler<'a> {
    pub data: DataContext,
    components: ComponentHandler<'a, HittamulTraveler<'a>>,
    output: Box<dyn std::io::Write>,

    is_prev_empty: bool,
    depth: usize
}

fn write_tag(write: &mut dyn std::io::Write, data: &DataContext, node: &Node) -> Result<(), io::Error> {
    if node.tag_name().namespace().is_some() {
        write!(write, "<{}",
            node.tag_name().name())?;
    } else {
        write!(write, "<{}", node.tag_name().name())?;
    }

    let attributes = node.attributes()
        .map(|attr| format!("{}=\"{}\"", attr.name(), data.substitute(attr.value())))
        .collect::<Vec<String>>()
        .join(" ");
    if !attributes.is_empty() {
        write!(write, " {}", attributes)?;
    }
    
    write!(write, ">")?;

    Ok(())
}

impl<'a> HittamulTraveler<'a> {
    fn new(
        data: DataContext,
        components: ComponentHandler<'a, HittamulTraveler<'a>>,
        output: Box<dyn std::io::Write>
    ) -> Self {
        Self { data: data, components, output, is_prev_empty: false, depth: 0 }
    }

    fn start(&mut self, document: &'a roxmltree::Document<'a>) {
        self.on_node(document.root());
    }

    fn on_node(&mut self, node: Node<'a, '_>) {
        node.children()
            .for_each(|x| self.generate_outer(x));
    }

    fn generate_inner(&mut self, node: Node<'a, '_>) {
        if node.is_text() && node.text().is_some() {
            let txt = node.text().unwrap();
            let trimmed = txt;
            if !trimmed.is_empty() {
                write!(self.output, "{}", self.data.substitute(&trimmed))
                    .expect("Failed to write to output");
                self.is_prev_empty = trimmed.is_empty();
            } 
        }

        for child in node.children() {
            self.generate_outer(child)
        }
    }

    fn generate_outer(&mut self, node: Node<'a, '_>) {
        if let Some(component) = self.components.get_component(get_node_name(node)) {
            return component(self, node);
        }

        if !node.tag_name().name().is_empty() {
            write_tag(&mut self.output, &self.data, &node)
                .expect("Failed to write to output");
            self.depth += 1;
        }

        self.generate_inner(node);

        if !node.tag_name().name().is_empty() {
            self.depth -= 1;
            write!(self.output, "</{0}>", node.tag_name().name())
                .expect("Failed to write to output");
        }
    }
}

use std::collections::{HashMap, VecDeque};

/// Component handler
/// T -> Component function context
struct ComponentHandler<'a, T> {
    components: HashMap<(String, String), Rc<dyn Fn(&mut T, Node<'a, '_>) + 'a>>
}

impl<'a, T> ComponentHandler<'a, T> {
    fn new() -> Self {
        Self {
            components: HashMap::new()
        }
    }

    fn add_component<F>(&mut self, name: (&str, &str), func: F) 
        where F : Fn(&mut T, Node<'a, '_>) + 'a {
        self.components.insert((name.0.to_string(), name.1.to_string()), Rc::new(func));
    }

    fn get_component(&self, tag: (&str, &str)) -> Option<Rc<dyn Fn(&mut T, Node<'a, '_>) + 'a>> {
        self.components.get(&(tag.0.to_string(), tag.1.to_string())).cloned()
    }
}

fn get_node_name<'a>(node: Node<'a, '_>) -> (&'a str, &'a str) {
    (node.tag_name().namespace().unwrap_or(""), node.tag_name().name())
}

use std::io::{self, prelude::*};
use clap::Parser;

/// Parsers and generates XML file from XML template and JSON data
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Template file
    #[arg(short, long)]
    template: String,

    /// Data file 
    #[arg(short, long)]
    data: String,

    /// Output file
    #[arg(short, long)]
    output: String
}


fn main() {
    let args = Args::parse();

    let data = std::fs::read_to_string(args.data)
        .expect("Data file does not exist");

    let data_json = serde_json::from_str(&data)
        .expect("Failed to parse data");

    let mut temp_path = std::env::temp_dir();
    temp_path.push(format!("{}.xml", std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()));

    let temp_output = std::fs::File::create(&temp_path)
        .expect("Failed to open output file");

    // let data_source = JsonDataSource::new(None, data_json);

    let content = std::fs::read_to_string(args.template)
        .expect("Template file does not exist");
    let doc = roxmltree::Document::parse(&content)
        .expect("Failed to parse");


    let mut components = ComponentHandler::<HittamulTraveler>::new();
    components.add_component(("hittamul.controls", "map"), |x: &mut HittamulTraveler, y| {
        let key = y.attribute("as")
            .expect("Element `map` requires `as` attribute");

        if let Some(source) = y.attribute("source") {
            if let Some(query) = x.data.query(&Query::from_json_path(source)) {
                if query.is_array() {
                    for item in query.as_array().unwrap() {
                        x.data.let_bind(key, item.clone());

                        x.generate_inner(y);

                        x.data.unbind(key);
                    }
                } else if query.is_null() {
                } else {
                    x.data.let_bind(key, query);

                    x.generate_inner(y);

                    x.data.unbind(key);
                }
                // if query.iter(Some(key)).count() == 0 {
                //     std::println!("Empty query result on `{}`", source);
                //     return;
                // }
                //
                // for item in query.iter(Some(key)) {
                //     let guard = x.data.let_bind(key, item);
                //     x.generate_inner(y);
                // }
            } else {
                std::println!("Empty query result on `{}`", source);
            }
        } else if let Some(range) = y.attribute("range") {
            let regex = Regex::new(r"([0-9]+)\.\.([0-9]+)")
                .expect("Invalid range regex");
            let matches = regex.captures(range).expect("Invalid range expression");
            let from = matches.get(1).unwrap().as_str().parse::<i32>().unwrap();
            let to = matches.get(2).unwrap().as_str().parse::<i32>().unwrap();

            for i in from..to {
                x.data.let_bind(key, serde_json::Value::Number(i.into()));
                x.generate_inner(y);
                x.data.unbind(key);
            }
        }
    });

    components.add_component(("hittamul.controls", "if"), |x: &mut HittamulTraveler, y| {
        let source = y.attribute("true")
            .or_else(|| y.attribute("false"))
            .expect("Element `if` requires `true` or `false` attribute");

        let is_negated = !y.attribute("true").is_some();

        let query = x.data.query(&Query::from_json_path(source));

        if query.is_none() {
            if is_negated {
                x.generate_inner(y);
            }
            return;
        }
        
        let is_true = match query.unwrap() {
            serde_json::Value::Bool(bool) => bool,
            _ => true 
        };
        println!("{} as is {}", source, is_true);

        if is_true == !is_negated {
            x.generate_inner(y);
        } 
    });

    components.add_component(("hittamul.controls", "def"), |x: &mut HittamulTraveler, y| {
        let tag_name = y.attribute("name")
            .expect("Element `def` requires `name` attribute");
        let ns = y.attribute("ns")
            .expect("Element `def` requires `ns` attribute");

        x.components.add_component((ns, tag_name), 
            move |x2: &mut HittamulTraveler, y2| {
                y2.attributes()
                    .for_each(|attr| {
                        x2.data.let_bind(attr.name(), x2.data.get_value(attr.value())
                            .unwrap_or(serde_json::Value::String(String::from(attr.value()))))
                    });

                let result = x2.generate_inner(y);
                y2.attributes().for_each(|attr| { x2.data.unbind(attr.name()); });

                return result;
            });
    });

    // components.add_component(("hittamul.controls", "include"), |x: &mut HittamulTraveler, y| {
    //     let href = y.attribute("href")
    //         .expect("Element `include` requires `href` attribute");
    //
    //     let content = match std::fs::read_to_string(href) {
    //         Ok(c) => c,
    //         Err(e) => panic!("Failed to read file! {}", e.to_string())
    //     };
    //
    //     let parsed = roxmltree::Document::parse(&content)
    //         .expect("Failed to parse");
    // });

    let mut traveler = HittamulTraveler::new(DataContext {
        bindings: data_json,
        hidden: HashMap::new()
    }, components, Box::from(temp_output));

    traveler.start(&doc);

    let output_path = args.output;
    std::fs::copy(&temp_path, &output_path).expect("The output destination does not exist.");
}
