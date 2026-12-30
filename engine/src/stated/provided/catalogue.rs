use crate::near::canonical::canonical_tree;
use crate::near::keys::{Bound, KeyMode, key_of};
use crate::near::tree::{Node, Tree, from_unit, none};
use crate::near::units::Unit;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

const KEYED: KeyMode<'static> = KeyMode {
    bound: Bound::Number,
    values: true,
    parameters: None,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Parameter {
    Text,
    List,
    Size,
}

#[derive(Debug, Deserialize)]
pub struct Library {
    pub module: String,
    pub function: String,
    pub since: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub does: String,
    #[serde(default)]
    pub names: Vec<String>,
    pub parameters: Vec<Parameter>,
    pub marks: Vec<String>,
    pub bodies: Vec<String>,
    pub libraries: Vec<Library>,
    #[serde(skip)]
    keys: BTreeSet<String>,
}

#[derive(Deserialize)]
pub struct Catalogue {
    pub script: Vec<Entry>,
    pub java: Vec<Entry>,
}

pub static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
    let mut read: Catalogue = serde_json::from_str(include_str!("catalogue.json")).expect("catalogue");
    for entry in &mut read.script {
        entry.keys = entry
            .bodies
            .iter()
            .map(|body| script_key(body).expect("script body"))
            .collect();
    }
    for entry in &mut read.java {
        entry.keys = entry
            .bodies
            .iter()
            .map(|body| java_key("text", body).expect("java body"))
            .collect();
    }
    read
});

impl Entry {
    pub fn hinted(&self, text: &str) -> bool {
        self.marks.iter().any(|mark| text.contains(mark.as_str()))
    }

    pub fn matches(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn named(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        self.names.iter().any(|word| name.contains(word.as_str()))
    }
}

fn class_members(inside: &str) -> Option<BTreeSet<char>> {
    let mut members = BTreeSet::new();
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        let member = if character == '\\' {
            characters.next()?
        } else {
            character
        };
        let special = match character {
            '\\' => member.is_alphanumeric(),
            '-' | ']' => true,
            '^' => members.is_empty(),
            _ => false,
        };
        if special {
            return None;
        }
        members.insert(member);
    }
    Some(members)
}

fn sorted_class(literal: &str) -> Option<String> {
    let (open, close) = if literal.starts_with("/([") {
        ("/([", "])/g")
    } else {
        ("/[", "]/g")
    };
    let members = class_members(literal.strip_prefix(open)?.strip_suffix(close)?)?;
    Some(format!("set {open}{}{close}", members.into_iter().collect::<String>()))
}

fn plain(node: &Tree) -> Tree {
    if node.is("type") {
        return none();
    }
    let children = node.children.iter().map(plain).collect();
    let sorted = node
        .value
        .as_deref()
        .filter(|_| node.literal.as_deref() == Some("regexp"))
        .and_then(sorted_class);
    let value = sorted.map(Arc::from).or_else(|| node.value.clone());
    Arc::new(Node {
        children,
        value,
        ..(**node).clone()
    })
}

fn key_of_unit(units: &[Unit]) -> Option<String> {
    let [unit] = units else { return None };
    Some(key_of(&canonical_tree(plain(&from_unit(&unit.tree))).tree, &KEYED))
}

fn raw_templates(function: &str) -> String {
    function
        .split("String.raw`")
        .skip(1)
        .filter_map(|rest| rest.split('`').next())
        .collect()
}

pub fn script_key(function: &str) -> Option<String> {
    let text = format!("const f = {function};\n");
    let wanted = crate::typescript::structure::reuse::Wanted {
        definitions: crate::typescript::structure::reuse::Detail::None,
        units: true,
    };
    let key = crate::typescript::with_parsed("f.ts", &text, |file| {
        let parsed = !file.panicked && file.errors.is_empty();
        let facts = parsed.then(|| crate::typescript::structure::reuse::file_facts(file, "f.ts", wanted))?;
        key_of_unit(&facts.near_duplicate_units)
    })?;
    Some(format!("{key} {}", raw_templates(function)))
}

pub fn java_key(parameter: &str, value: &str) -> Option<String> {
    let text = format!("class C {{ boolean f(String {parameter}) {{ return {value}; }} }}");
    key_of_unit(&crate::java::reuse::parse_units(&text, "C.java").ok()?)
}
