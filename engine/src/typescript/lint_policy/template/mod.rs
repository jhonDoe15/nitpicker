//! What the lint policy says differently per project. In its values `"$name"` stands for a value of the project, and
//! a key whose value is `null` is left out. In a list `"...$name"` stands for the items of a list. An object with a
//! `$` key stands for something else: `{"$when": condition, "$is": value, "$else": value}`,
//! `{"$eachSourceRoot": [glob]}` for the globs below each source root, `{"$unique": [item]}` for a list without
//! repeats, `{"$text": [part]}` for one text of several parts.
pub mod condition;

use super::json::Json;
use crate::typescript::lint_config::Ordered;
use crate::typescript::runner::layout::roots::under_root;
use condition::holds;
use rustc_hash::{FxHashMap, FxHashSet};

const SOURCE_ROOTS: &str = "sourceRoots";

/// The values of a project by name. Every name the policy uses must be there, `null` where the project has no value.
#[derive(Default, Clone)]
pub struct Values(FxHashMap<String, Json>);

impl Values {
    pub fn set(&mut self, name: &str, value: impl Into<Json>) {
        self.0.insert(name.to_string(), value.into());
    }

    pub fn add(&mut self, fields: &Ordered<Json>) {
        for (name, value) in &fields.0 {
            self.0.insert(name.clone(), value.clone());
        }
    }

    pub fn of(&self, name: &str) -> Result<&Json, String> {
        self.0
            .get(name)
            .ok_or_else(|| format!("the engine is older than this nitpicker: the lint policy has no value {name}"))
    }

    pub fn list(&self, name: &str) -> Result<&[Json], String> {
        match self.of(name)? {
            Json::List(items) => Ok(items),
            value if value.is("null") => Ok(&[]),
            _ => Err(format!("the lint policy wants a list as {name}")),
        }
    }

    fn below_source_roots(&self, globs: &[Json]) -> Result<Vec<Json>, String> {
        let mut below = Vec::new();
        for root in self.list(SOURCE_ROOTS)? {
            for glob in globs {
                let (Some(root), Some(glob)) = (root.text(), glob.text()) else {
                    return Err("the lint policy wants source roots and globs as text".to_string());
                };
                below.push(Json::Text(under_root(root, glob)));
            }
        }
        Ok(below)
    }

    /// The branch of `{"$when", "$is", "$else"}` that holds for the project.
    fn chosen<'j>(&self, condition: &str, choice: &'j Json) -> Result<Option<&'j Json>, String> {
        let branch = if holds(condition, self)? { "$is" } else { "$else" };
        Ok(choice.field(branch))
    }

    fn add_item(&self, item: &Json, list: &mut Vec<Json>) -> Result<(), String> {
        if let Some(name) = item.text().and_then(|text| text.strip_prefix("...$")) {
            list.extend_from_slice(self.list(name)?);
        } else if let Some(condition) = item.field("$when").and_then(Json::text) {
            if let Some(chosen) = self.chosen(condition, item)? {
                self.add_item(chosen, list)?;
            }
        } else if let Some(Json::List(globs)) = item.field("$eachSourceRoot") {
            list.extend(self.below_source_roots(globs)?);
        } else {
            list.extend(self.filled(item)?);
        }
        Ok(())
    }

    fn filled_list(&self, items: &[Json]) -> Result<Vec<Json>, String> {
        let mut list = Vec::with_capacity(items.len());
        for item in items {
            self.add_item(item, &mut list)?;
        }
        Ok(list)
    }

    fn filled_object(&self, object: &Json, fields: &Ordered<Json>) -> Result<Option<Json>, String> {
        if let Some(condition) = object.field("$when").and_then(Json::text) {
            let chosen = self.chosen(condition, object)?;
            return chosen.map_or(Ok(None), |chosen| self.filled(chosen));
        }
        if let Some(Json::List(items)) = object.field("$unique") {
            return self.filled_list(items).map(|list| Some(Json::List(unique(list))));
        }
        if let Some(Json::List(parts)) = object.field("$text") {
            let parts = self.filled_list(parts)?;
            let texts: Option<Vec<&str>> = parts.iter().map(Json::text).collect();
            let texts = texts.ok_or_else(|| "the lint policy wants the parts of a text as text".to_string())?;
            return Ok(Some(Json::Text(texts.concat())));
        }
        let mut filled = Vec::with_capacity(fields.0.len());
        for (key, value) in &fields.0 {
            if let Some(value) = self.filled(value)? {
                filled.push((key.clone(), value));
            }
        }
        Ok(Some(Json::Object(Ordered(filled))))
    }

    /// What a value of the policy is in this project; nothing where the project has no value.
    pub fn filled(&self, value: &Json) -> Result<Option<Json>, String> {
        match value {
            Json::Text(text) => match text.strip_prefix('$') {
                Some(name) => self.of(name).map(|value| (!value.is("null")).then(|| value.clone())),
                None => Ok(Some(value.clone())),
            },
            Json::List(items) => self.filled_list(items).map(|list| Some(Json::List(list))),
            Json::Object(fields) => self.filled_object(value, fields),
            Json::Other(_) => Ok(Some(value.clone())),
        }
    }
}

fn unique(list: Vec<Json>) -> Vec<Json> {
    let mut known = FxHashSet::default();
    list.into_iter()
        .filter(|item| item.text().is_none_or(|text| known.insert(text.to_string())))
        .collect()
}
