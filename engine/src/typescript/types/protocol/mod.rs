//! What the server names by reference and the engine by number. The server sends a symbol as a reference
//! (its number and the parsed file that owns it) and wants the whole reference back in questions; the
//! engine keeps symbols by number. Nodes go out in the short form of their handle.
pub mod handles;

use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Fields of answers that hold a symbol in the short form `{id, file}`.
const SHORT_SYMBOL_FIELDS: [&str; 5] = ["symbol", "aliasSymbol", "parent", "exportSymbol", "thisParameter"];

#[derive(Default)]
pub struct References {
    /// Whole references by symbol number, as the server sent them.
    symbols: HashMap<u64, Value>,
    /// Symbols seen only in the short form, with the number of the file that owns them.
    owners: HashMap<u64, Option<String>>,
    /// Descriptions of parsed files by their number, as symbol references carry them.
    files: HashMap<String, Value>,
}

impl References {
    /// Forgets every symbol and file learnt so far: their numbers belong to the snapshot they came from.
    pub fn forget(&mut self) {
        *self = References::default();
    }

    /// How many symbols and parsed files are remembered.
    #[cfg(test)]
    pub fn remembered(&self) -> usize {
        self.symbols.len() + self.owners.len() + self.files.len()
    }

    /// Learns the references in an answer and puts the engine's numbers in their place: a whole symbol gets
    /// its number as `id`, a short one becomes its number.
    pub fn read(&mut self, answer: &mut Value) {
        match answer {
            Value::Array(items) => items.iter_mut().for_each(|item| self.read(item)),
            Value::Object(fields) => {
                self.learn(fields);
                for (name, value) in fields.iter_mut() {
                    if SHORT_SYMBOL_FIELDS.contains(&name.as_str()) {
                        if let Some(id) = self.short(value) {
                            *value = json!(id);
                            continue;
                        }
                    }
                    self.read(value);
                }
            }
            _ => {}
        }
    }

    fn learn(&mut self, fields: &mut Map<String, Value>) {
        let Some(reference) = fields.get("reference").filter(|reference| reference.is_object()) else {
            return;
        };
        let Some(id) = reference["id"].as_u64() else { return };
        if let Some(file) = reference["file"]["nodeId"].as_str() {
            self.files
                .entry(file.to_string())
                .or_insert_with(|| reference["file"].clone());
        }
        self.symbols.insert(id, reference.clone());
        fields.insert("id".to_string(), json!(id));
    }

    fn short(&mut self, value: &Value) -> Option<u64> {
        let fields = value.as_object()?;
        let id = fields.get("id")?.as_u64()?;
        let file = match fields.get("file") {
            None => None,
            Some(file) => Some(file.as_str()?.to_string()),
        };
        if fields.len() > 1 + usize::from(file.is_some()) {
            return None;
        }
        if !self.symbols.contains_key(&id) {
            self.owners.insert(id, file);
        }
        Some(id)
    }

    /// Puts whole references in place of the symbol numbers of a question and the short form in place of
    /// the node handles of `location` and `locations`. `snapshot` and `project` own the symbols that belong
    /// to no file.
    pub fn write(&self, question: &mut Value, snapshot: u64, project: u64) -> Result<(), String> {
        match question {
            Value::Array(items) => items
                .iter_mut()
                .try_for_each(|item| self.write(item, snapshot, project)),
            Value::Object(fields) => {
                for (name, value) in fields.iter_mut() {
                    match (name.as_str(), &*value) {
                        ("symbol", Value::Number(_)) => *value = self.reference(value, snapshot, project)?,
                        ("symbols", Value::Array(_)) => {
                            for item in value.as_array_mut().into_iter().flatten() {
                                *item = self.reference(item, snapshot, project)?;
                            }
                        }
                        ("location" | "locations", _) => shorten(value),
                        _ => self.write(value, snapshot, project)?,
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn reference(&self, number: &Value, snapshot: u64, project: u64) -> Result<Value, String> {
        let id = number.as_u64().ok_or("a symbol number is not a whole number")?;
        if let Some(reference) = self.symbols.get(&id) {
            return Ok(reference.clone());
        }
        match self.owners.get(&id) {
            Some(Some(file)) => {
                let file = self
                    .files
                    .get(file)
                    .ok_or_else(|| format!("symbol {id} belongs to a file the server has not described"))?;
                Ok(json!({ "kind": 0, "file": file, "id": id }))
            }
            Some(None) => Ok(json!({ "kind": 1, "snapshot": snapshot, "project": project, "id": id })),
            None => Err(format!("symbol {id} was never sent by the server")),
        }
    }
}

fn shorten(value: &mut Value) {
    match value {
        Value::String(handle) => {
            if let Some(short) = handles::request_handle(handle) {
                *handle = short;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(shorten),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
