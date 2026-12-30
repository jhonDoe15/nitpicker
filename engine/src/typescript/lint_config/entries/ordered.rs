//! JSON objects that keep the order of their keys, as the JavaScript that merges a config keeps it.
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::value::RawValue;
use std::fmt;
use std::marker::PhantomData;

#[derive(Clone, Debug)]
pub struct Ordered<T>(pub Vec<(String, T)>);

impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Ordered(Vec::new())
    }
}

impl<T> Ordered<T> {
    pub fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        self.0
            .iter_mut()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value)
    }

    /// Sets a key where it already is, or at the end.
    pub fn set(&mut self, key: &str, value: T) {
        match self.get_mut(key) {
            Some(known) => *known = value,
            None => self.0.push((key.to_string(), value)),
        }
    }
}

struct Entries<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for Entries<T> {
    type Value = Ordered<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered<T>, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(Ordered(entries))
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ordered<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Entries(PhantomData))
    }
}

impl<T: Serialize> Serialize for Ordered<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

/// A setting of a config: objects merge key by key, anything else is replaced as a whole.
#[derive(Clone, Debug)]
pub enum Setting {
    Object(Ordered<Setting>),
    Other(Box<RawValue>),
}

impl Default for Setting {
    fn default() -> Self {
        Setting::Object(Ordered::default())
    }
}

impl<'de> Deserialize<'de> for Setting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        if !raw.get().starts_with('{') {
            return Ok(Setting::Other(raw));
        }
        serde_json::from_str(raw.get())
            .map(Setting::Object)
            .map_err(serde::de::Error::custom)
    }
}

impl Serialize for Setting {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Setting::Object(entries) => entries.serialize(serializer),
            Setting::Other(raw) => raw.serialize(serializer),
        }
    }
}

impl Setting {
    pub fn merge(&mut self, later: &Setting) {
        match (self, later) {
            (Setting::Object(known), Setting::Object(later)) => {
                for (key, value) in &later.0 {
                    match known.get_mut(key) {
                        Some(earlier) => earlier.merge(value),
                        None => known.0.push((key.clone(), value.clone())),
                    }
                }
            }
            (known, later) => *known = later.clone(),
        }
    }
}
