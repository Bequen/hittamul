use jsonpath_rust::query::js_path_process;

use crate::data::query::Query;
use crate::data::data_source::{DataSource, Value};

pub struct JsonDataSource {
    value: serde_json::Value
}

impl JsonDataSource {
    pub fn new(key: Option<&str>, value: serde_json::Value) -> Self {
        if key.is_some() {
            let mut map = serde_json::Map::new();
            map.insert(key.unwrap().to_string(), value);
            return Self { 
                value: serde_json::Value::Object(map)
            };
        }

        Self { value }
    }
}

fn json_number_to_value(number: &serde_json::Number) -> Value {
    if number.is_i64() {
        Value::Int(number.as_i64().unwrap())
    } else if number.is_u64() {
        Value::Uint(number.as_u64().unwrap())
    } else if number.is_f64() {
        Value::Float(number.as_f64().unwrap())
    } else {
        Value::Int(0)
    }
}

fn json_value_to_value(value: &serde_json::Value) -> Option<Value> {
    match value {
        serde_json::Value::Bool(value) => Some(Value::Bool(value.clone())),
        serde_json::Value::Number(num) => Some(json_number_to_value(&num)),
        serde_json::Value::String(str) => Some(Value::String(str.to_string())),
        serde_json::Value::Array(arr) => {
            if arr.len() == 1 {
                return json_value_to_value(&arr[0]);
            } else {
                return None;
            }
        },
        _ => None
    }
}

impl DataSource for JsonDataSource {
    fn query<'a>(&'a self, query: &Query) -> Option<Box<dyn DataSource>> {
        if let Ok(result) = js_path_process(&query.query, &self.value) {
            if result.len() > 0 {
                return Some(Box::from(JsonDataSource::new(None,
                    serde_json::Value::Array(result
                        .into_iter()
                        .map(|r| r.val().clone())
                        .collect::<Vec<serde_json::Value>>()))));
            }
        }

        return None;
    }

    fn value(&self, name: Option<&str>) -> Option<Value> {
        // try to expand as value
        if name.is_none() {
            return json_value_to_value(&self.value);
        }

        if let Some(value) = self.value.get(name.unwrap()) {
            return json_value_to_value(value);
        }

        None
    }

    fn iter<'a>(&'a self, key: Option<&str>) -> std::slice::Iter<serde_json::Value> {
        // if key.is_some() {
        //     return match self.value {
        //         serde_json::Value::Array(arr) => arr.iter(),
        //         _ => std::slice::Iter::default()
        //     };
        // }

        return std::slice::Iter::default();
        // if key.is_some() {
        //     return Box::from(JsonDataSourceIterator {
        //         source: self,
        //         idx: 0,
        //         key: Some(key.unwrap().into())
        //     });
        // }
        //
        // Box::from(JsonDataSourceIterator {
        //     source: self,
        //     idx: 0,
        //     key: None 
        // })
    }
}

struct JsonDataSourceIterator<'a> {
    source: &'a JsonDataSource,
    idx: usize,
    key: Option<String>
}

impl<'a> Iterator for JsonDataSourceIterator<'a> {
    type Item = Box<dyn DataSource>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.source.value.is_array() && 
            self.source.value.as_array().unwrap().len() > self.idx as usize 
        {
            let result = JsonDataSource::new(
                self.key.as_deref(), 
                self.source.value.as_array()
                .unwrap()
                .get(self.idx)
                .unwrap().clone());

            self.idx = self.idx + 1;
            return Some(Box::from(result));
        }

        None
    }
}
