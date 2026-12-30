//! JSON that keeps the order of its keys and the text of its numbers: options reach a rule as the policy writes them.
use crate::typescript::lint_config::Ordered;
use serde::de::{Deserialize, Deserializer, Error};
use serde::ser::{Serialize, Serializer};
use serde_json::value::RawValue;

#[derive(Clone, Debug)]
pub enum Json {
    Object(Ordered<Json>),
    List(Vec<Json>),
    Text(String),
    /// A number, `true`, `false` or `null`.
    Other(Box<RawValue>),
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        let text = raw.get();
        match text.as_bytes().first() {
            Some(b'{') => serde_json::from_str(text).map(Json::Object).map_err(Error::custom),
            Some(b'[') => serde_json::from_str(text).map(Json::List).map_err(Error::custom),
            Some(b'"') => serde_json::from_str(text).map(Json::Text).map_err(Error::custom),
            _ => Ok(Json::Other(raw)),
        }
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Json::Object(fields) => fields.serialize(serializer),
            Json::List(items) => items.serialize(serializer),
            Json::Text(text) => text.serialize(serializer),
            Json::Other(raw) => raw.serialize(serializer),
        }
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Json {
        let text = if value { "true" } else { "false" };
        Json::Other(RawValue::from_string(text.to_string()).expect("a boolean is JSON"))
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Json {
        Json::Text(text.to_string())
    }
}

impl From<&[String]> for Json {
    fn from(texts: &[String]) -> Json {
        Json::List(texts.iter().cloned().map(Json::Text).collect())
    }
}

impl Json {
    pub fn is(&self, literal: &str) -> bool {
        matches!(self, Json::Other(raw) if raw.get() == literal)
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn field(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.0.iter().find(|(key, _)| key == name).map(|(_, value)| value),
            _ => None,
        }
    }
}
