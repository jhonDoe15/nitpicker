//! The units the condition rules read, and what all units of a project say together.
use super::node::raw::{RawNode, from_raw};
use super::node::{Text, Tree};
use super::reading::owner_of;
use super::reading::predicates::HelperTable;
use crate::near::inline::{is_word, label_of};
use crate::near::text::mapped_surrogates;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Java,
    Kotlin,
    Python,
    Go,
    /// Rust, whose trees need no reading of their own.
    Other,
}

impl Language {
    pub fn of(file: &str) -> Language {
        match file.rsplit_once('.') {
            Some((_, "java")) => Language::Java,
            Some((_, "kt")) => Language::Kotlin,
            Some((_, "py")) => Language::Python,
            Some((_, "go")) => Language::Go,
            _ => Language::Other,
        }
    }

    pub fn is_jvm(self) -> bool {
        matches!(self, Language::Java | Language::Kotlin)
    }
}

#[derive(Deserialize, Default)]
pub struct Imports {
    pub names: Vec<String>,
    pub stars: Vec<String>,
    pub classes: Vec<String>,
}

#[derive(Deserialize)]
struct Header {
    file: String,
    name: String,
    #[serde(rename = "final", default)]
    is_final: bool,
    imports: Option<Imports>,
    /// The rules that have an exception for the file.
    #[serde(default)]
    excepted: Vec<String>,
}

pub struct Unit {
    pub file: String,
    pub name: String,
    pub is_final: bool,
    pub imports: Option<Imports>,
    pub excepted: Vec<String>,
    pub language: Language,
    pub tree: Tree,
}

/// The unit of a line with what is known about it and a line with its tree.
pub fn read(header: &str, tree: &str) -> Result<Unit, serde_json::Error> {
    let header: Header = serde_json::from_str(&mapped_surrogates(header))?;
    let tree = mapped_surrogates(tree);
    let mut input = serde_json::Deserializer::from_str(&tree);
    input.disable_recursion_limit();
    let raw = RawNode::deserialize(&mut input)?;
    input.end()?;
    Ok(Unit {
        language: Language::of(&header.file),
        file: header.file,
        name: header.name,
        is_final: header.is_final,
        imports: header.imports,
        excepted: header.excepted,
        tree: from_raw(raw),
    })
}

pub struct Shared<'u> {
    pub getters: FxHashMap<&'u str, FxHashSet<Text>>,
    pub helpers: HelperTable<'u>,
    /// The functions Kotlin files declare outside a class, which hide the standard library's.
    pub defined: FxHashSet<Text>,
    pub classes: HashSet<String>,
}

/// Whether the function only returns a field that no other thread changes.
fn is_field_getter(unit: &Unit) -> bool {
    let tree = &unit.tree;
    if !unit.is_final || !tree.is("function") || !tree.child(1).children.is_empty() {
        return false;
    }
    let body = tree.children.get(2).filter(|body| body.is("block"));
    let Some([only]) = body.map(|body| &body.children[..]) else {
        return false;
    };
    let returned = only.children.first().filter(|_| only.is("return"));
    returned.is_some_and(|value| {
        let on_this = value.is("member") && value.children.first().is_some_and(|owner| owner.is("this"));
        (value.is_name("free") || on_this) && !value.unstable
    })
}

/// `Owner#name` of a method label `Owner.name(..)`.
fn getter_name(name: &str) -> Option<Text> {
    let (owner, rest) = owner_of(name)?;
    let (method, _) = rest.split_once('(')?;
    is_word(method).then(|| format!("{owner}#{method}").into())
}

impl<'u> Shared<'u> {
    pub fn of(units: &'u [Unit]) -> Shared<'u> {
        let mut getters: FxHashMap<&str, FxHashSet<Text>> = FxHashMap::default();
        for unit in units.iter().filter(|unit| is_field_getter(unit)) {
            if let Some(getter) = getter_name(&unit.name) {
                getters.entry(&unit.file).or_default().insert(getter);
            }
        }
        let outside = units
            .iter()
            .filter(|unit| unit.language == Language::Kotlin)
            .filter_map(|unit| label_of(&unit.name))
            .filter(|label| label.owner.is_empty());
        Shared {
            getters,
            helpers: HelperTable::of(units),
            defined: outside.map(|label| label.name.into()).collect(),
            classes: units
                .iter()
                .filter_map(|unit| unit.imports.as_ref())
                .flat_map(|imports| imports.classes.iter().cloned())
                .collect(),
        }
    }
}
