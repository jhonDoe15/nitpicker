//! JSON read as the TypeScript compiler reads a config file: comments and trailing commas are fine, a syntax error
//! is noted and the parser goes on with what it can still read, and a value it cannot convert is `Undefined`.
mod parser;
mod scan;
mod skip;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Json::Text(text) = self { Some(text) } else { None }
    }

    /// The keys in the order JavaScript gives them: array-index keys ascending first, then the rest as written.
    pub fn keys(&self) -> Vec<&str> {
        let Json::Object(entries) = self else { return Vec::new() };
        let mut indexes: Vec<(u32, &str)> = entries
            .iter()
            .filter_map(|(key, _)| index_key(key).map(|index| (index, key.as_str())))
            .collect();
        indexes.sort_unstable();
        let rest = entries
            .iter()
            .map(|(key, _)| key.as_str())
            .filter(|key| index_key(key).is_none());
        indexes.into_iter().map(|(_, key)| key).chain(rest).collect()
    }

    /// Whether JavaScript reads it as an object: an object or a list.
    pub fn is_object_like(&self) -> bool {
        matches!(self, Json::Object(_) | Json::List(_))
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Json::Undefined | Json::Null => false,
            Json::Bool(value) => *value,
            Json::Number(value) => *value != 0.0 && !value.is_nan(),
            Json::Text(text) => !text.is_empty(),
            Json::List(_) | Json::Object(_) => true,
        }
    }
}

fn index_key(key: &str) -> Option<u32> {
    let canonical =
        key == "0" || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit()));
    canonical
        .then(|| key.parse::<u32>().ok().filter(|index| *index < u32::MAX))
        .flatten()
}

pub fn insert(entries: &mut Vec<(String, Json)>, key: String, value: Json) {
    match entries.iter_mut().find(|(name, _)| *name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

/// What the compiler's lenient read gives, whether it met a syntax error on the way, and whether the read may differ
/// from the compiler's: past a value or member that is not JSON, the compiler's expression parser decides what is
/// kept, and this reader only skips it.
pub struct Read {
    pub value: Json,
    pub broken: bool,
    pub unsure: bool,
}

pub fn read(text: &str) -> Read {
    let mut parser = parser::Parser::new(text);
    let value = parser.root();
    Read {
        value,
        broken: parser.broken,
        unsure: parser.skipped,
    }
}

/// A `package.json` as the compiler reads it: strict JSON, else the lenient read when it has no syntax error.
pub fn package(text: &str) -> Json {
    if text.is_empty() {
        return Json::Object(Vec::new());
    }
    let found = read(text);
    if found.broken {
        Json::Object(Vec::new())
    } else {
        found.value
    }
}
