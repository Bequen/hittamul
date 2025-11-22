use std::{collections::HashMap, fmt::Debug};

use jsonpath_rust::query::queryable::Queryable;

use crate::data::data_source::DataSource;

struct DataContext {
    bindings: HashMap<String, Box<dyn DataSource>>
}

impl Default for DataContext {
    fn default() -> Self {
        Self {
            bindings: HashMap::new()
        }
    }
}

impl Clone for DataContext {
    fn clone(&self) -> Self {
        Self {
            bindings: HashMap::new()
        }
    }
}

impl Debug for DataContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}
