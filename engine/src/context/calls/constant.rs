use serde::{Serialize, Serializer};
use std::fmt;
use std::ops::Deref;

/// A constant as the code writes it. An enum member also carries where its enum is declared, so that members of two
/// enums with the same name differ; reports show only the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constant {
    shown: String,
    declared: Option<String>,
}

impl Constant {
    pub fn member(shown: String, declared: String) -> Self {
        Constant {
            shown,
            declared: Some(declared),
        }
    }
}

impl From<String> for Constant {
    fn from(shown: String) -> Self {
        Constant { shown, declared: None }
    }
}

impl Deref for Constant {
    type Target = str;

    fn deref(&self) -> &str {
        &self.shown
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.shown)
    }
}

impl Serialize for Constant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.shown)
    }
}
