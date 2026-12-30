//! The `package.json` a file goes by: the closest one above it, or with `combinedDependencies` all of them up to the
//! project, the closest first.
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const BUNDLED: &str = "bundledDependencies";
const BUNDLES: &str = "bundleDependencies";
const WORKSPACES: &str = "workspaces";

type Fields = Map<String, Value>;
type Found = Option<Arc<Value>>;

/// A `package.json`: `Err` when there is none, `Ok(None)` when it is not JSON.
fn read(folder: &Path) -> Result<Option<Value>, ()> {
    let bytes = std::fs::read(folder.join("package.json")).map_err(|_| ())?;
    Ok(serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok())
}

/// The manifest with `true` for everything bundled written out as the list it stands for, and any other value that is
/// no list as an empty one.
fn normalized(manifest: Value) -> Value {
    let Value::Object(mut fields) = manifest else {
        return manifest;
    };
    let every: Vec<Value> = match fields.get("dependencies") {
        Some(Value::Object(listed)) => listed.keys().cloned().map(Value::String).collect(),
        _ => Vec::new(),
    };
    for name in [BUNDLES, BUNDLED] {
        if let Some(held) = fields.get_mut(name).filter(|held| !held.is_array()) {
            *held = Value::Array(if *held == Value::Bool(true) {
                every.clone()
            } else {
                Vec::new()
            });
        }
    }
    Value::Object(fields)
}

fn is_merged(name: &str) -> bool {
    name.ends_with("ependencies") || name == WORKSPACES || name == "imports"
}

/// The fields that count, with the one spelling of the bundled list, which goes to the end when it is renamed.
fn interesting(manifest: Value) -> Fields {
    let Value::Object(mut fields) = normalized(manifest) else {
        return Fields::new();
    };
    if let Some(bundled) = fields.shift_remove(BUNDLES) {
        fields.insert(BUNDLED.to_string(), bundled);
    }
    fields.retain(|name, _| is_merged(name));
    fields
}

fn joined(name: &str, near: Option<&Value>, far: Option<&Value>) -> Result<Value, String> {
    let present = |value: Option<&Value>| value.filter(|value| !value.is_null()).cloned();
    if name.starts_with("bundle") || name == WORKSPACES {
        let mut items: Vec<Value> = Vec::new();
        for list in [near, far].into_iter().filter_map(present) {
            let Value::Array(list) = list else {
                return Err(format!("the field {name} of a package.json is not a list"));
            };
            for item in list {
                if !items.contains(&item) {
                    items.push(item);
                }
            }
        }
        return Ok(Value::Array(items));
    }
    let mut merged = Fields::new();
    for fields in [far, near].into_iter().filter_map(present) {
        let Value::Object(fields) = fields else {
            return Err(format!("the field {name} of a package.json is not an object"));
        };
        merged.extend(fields);
    }
    Ok(Value::Object(merged))
}

fn merged(near: Fields, far: Value) -> Result<Fields, String> {
    let far = interesting(far);
    let near = interesting(Value::Object(near));
    let mut names: Vec<&String> = near.keys().collect();
    names.extend(far.keys().filter(|name| !near.contains_key(*name)));
    names
        .into_iter()
        .map(|name| Ok((name.clone(), joined(name, near.get(name), far.get(name))?)))
        .collect()
}

pub struct Manifests {
    base: PathBuf,
    combined: bool,
    known: Mutex<HashMap<PathBuf, Result<Found, String>>>,
}

impl Manifests {
    pub fn new(base: &Path, combined: bool) -> Manifests {
        Manifests {
            base: base.to_path_buf(),
            combined,
            known: Mutex::default(),
        }
    }

    fn closest(folder: &Path) -> Found {
        let manifest = folder.ancestors().find_map(|folder| read(folder).ok())?;
        manifest.map(normalized).map(Arc::new)
    }

    fn every(&self, folder: &Path) -> Result<Found, String> {
        if !folder.starts_with(&self.base) {
            return Err("a file outside the project with combinedDependencies".to_string());
        }
        let mut fields = Fields::new();
        for folder in folder.ancestors() {
            let own = read(folder).ok().flatten().unwrap_or(Value::Object(Fields::new()));
            fields = merged(fields, own)?;
            if folder == self.base {
                break;
            }
        }
        Ok((!fields.is_empty()).then(|| Arc::new(Value::Object(fields))))
    }

    /// The manifest for the files of `folder`.
    pub fn of(&self, folder: &Path) -> Result<Found, String> {
        if let Some(known) = self.known.lock().expect("manifests").get(folder) {
            return known.clone();
        }
        let found = if self.combined {
            self.every(folder)
        } else {
            Ok(Self::closest(folder))
        };
        let known = found.clone();
        self.known
            .lock()
            .expect("manifests")
            .insert(folder.to_path_buf(), known);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{Fields, merged, normalized};
    use serde_json::{Value, json};

    fn fields(value: Value) -> Fields {
        value.as_object().expect("an object").clone()
    }

    #[test]
    fn what_is_bundled_is_always_a_list() {
        let everything = json!({ "dependencies": { "a": "1", "b": "1" }, "bundleDependencies": true });
        assert_eq!(normalized(everything)["bundleDependencies"], json!(["a", "b"]));
        assert_eq!(
            normalized(json!({ "bundledDependencies": null }))["bundledDependencies"],
            json!([])
        );
    }

    #[test]
    fn the_closest_manifest_wins() {
        let near = fields(json!({ "name": "near", "dependencies": { "a": "1" }, "bundleDependencies": ["a"] }));
        let far =
            json!({ "devDependencies": { "c": "1" }, "dependencies": { "a": "2", "b": "2" }, "workspaces": ["x"] });
        assert_eq!(
            Value::Object(merged(near, far).expect("merged")).to_string(),
            "{\"dependencies\":{\"a\":\"1\",\"b\":\"2\"},\"bundledDependencies\":[\"a\"],\
             \"devDependencies\":{\"c\":\"1\"},\"workspaces\":[\"x\"]}"
        );
    }

    #[test]
    fn a_list_that_is_none_is_left_to_dependency_cruiser() {
        assert!(merged(fields(json!({ "workspaces": { "packages": ["a"] } })), json!({})).is_err());
    }
}
