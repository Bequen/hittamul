use jsonpath_rust::query::queryable::Queryable;

use crate::data::query::Query;
use std::fmt::{Debug, Display, Error, Formatter};

pub enum Value {
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    String(String)
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), Error> {
        match self {
            Value::Bool(value) => write!(f, "{}", value.to_string()),
            Value::Int(value) => write!(f, "{}", value.to_string()),
            Value::Uint(value) => write!(f, "{}", value.to_string()),
            Value::Float(value) => write!(f, "{}", value.to_string()),
            Value::String(value) => write!(f, "{}", value),
        }
    }
}

pub trait DataSource {
    fn query(&self, query: &Query) -> Option<Box<dyn DataSource>>;

    fn value(&self, name: Option<&str>) -> Option<Value>;

    fn iter<'a>(&'a self, key: Option<&str>) -> std::slice::Iter<serde_json::Value>;
}

pub struct Bindings {

}
