use jsonpath_rust::parser::model::JpQuery;
use jsonpath_rust::parser::parse_json_path;

pub struct Query {
    pub query: JpQuery
}

impl Query {
    pub fn from_json_path(path: &str) -> Self {
        Self {
            query: parse_json_path(path).unwrap()
        }
    }
}
