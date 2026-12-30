//! Strict JSON as `JSON.parse` reads it: the last value of a key that is written twice, at the place of the first.
use super::{Json, insert};
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

struct Value;

impl<'de> Visitor<'de> for Value {
    type Value = Json;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Json, E> {
        Ok(Json::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Json, E> {
        Ok(Json::Number(value as f64))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Json, E> {
        Ok(Json::Number(value as f64))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Json, E> {
        Ok(Json::Number(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Json, E> {
        Ok(Json::Text(value.to_string()))
    }

    fn visit_seq<Items: SeqAccess<'de>>(self, mut items: Items) -> Result<Json, Items::Error> {
        let mut found = Vec::new();
        while let Some(item) = items.next_element()? {
            found.push(item);
        }
        Ok(Json::List(found))
    }

    fn visit_map<Members: MapAccess<'de>>(self, mut members: Members) -> Result<Json, Members::Error> {
        let mut found = Vec::new();
        while let Some((key, value)) = members.next_entry()? {
            insert(&mut found, key, value);
        }
        Ok(Json::Object(found))
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Json, From::Error> {
        from.deserialize_any(Value)
    }
}

/// The object a text holds, `None` when it holds something else or is not strict JSON.
pub fn object(text: &str) -> Option<Json> {
    serde_json::from_str(text)
        .ok()
        .filter(|value| matches!(value, Json::Object(_)))
}
