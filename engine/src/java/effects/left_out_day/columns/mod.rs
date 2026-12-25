pub mod holds;
pub mod tables;
pub mod types;

use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Column {
    pub class: Arc<str>,
    pub name: Arc<str>,
    pub shown: String,
}

pub fn simple(class: &str) -> &str {
    class.rsplit(['/', '$']).next().unwrap_or(class)
}

impl Column {
    pub fn of(class: &Arc<str>, name: &Arc<str>) -> Column {
        let shown = format!("{}.{name}", simple(class));
        Column {
            class: class.clone(),
            name: name.clone(),
            shown,
        }
    }

    pub fn same(&self, other: &Column) -> bool {
        self.class == other.class && self.name == other.name
    }
}
