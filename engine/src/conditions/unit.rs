//! The units the condition rules read, and what all units of a project say together.
use super::node::neutral::from_neutral;
use super::node::raw;
use super::node::{Text, Tree};
use super::reading::owner_of;
use super::reading::predicates::HelperTable;
use crate::near::inline::{is_word, label_of};
use crate::near::report::Read;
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
    /// Rust, TypeScript and JavaScript, whose trees need no reading of their own.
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

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    DecidedCondition,
    DuplicateBranch,
    IntegerSlip,
    ResultSlip,
    ShorterCondition,
}

impl Rule {
    pub const ALL: [Rule; 5] = [
        Rule::DecidedCondition,
        Rule::DuplicateBranch,
        Rule::IntegerSlip,
        Rule::ResultSlip,
        Rule::ShorterCondition,
    ];

    /// Whether the rule looks at what the values of a unit can be, not only at how it is written.
    pub fn reads_values(self) -> bool {
        matches!(self, Rule::DecidedCondition | Rule::IntegerSlip)
    }

    pub fn id(self) -> &'static str {
        match self {
            Rule::DecidedCondition => "decided-condition",
            Rule::DuplicateBranch => "duplicate-branch",
            Rule::IntegerSlip => "integer-slip",
            Rule::ResultSlip => "result-slip",
            Rule::ShorterCondition => "shorter-condition",
        }
    }
}

#[derive(Deserialize)]
struct Header {
    file: String,
    name: String,
    #[serde(rename = "final", default)]
    is_final: bool,
    imports: Option<Imports>,
    /// The rules that check the unit; an exception turns one off for a file.
    rules: Vec<Rule>,
}

pub struct Unit {
    pub file: String,
    pub name: String,
    pub is_final: bool,
    pub imports: Option<Imports>,
    pub rules: Vec<Rule>,
    pub language: Language,
    pub tree: Tree,
}

impl Unit {
    /// The unit of a function that has been compared with others, with the rules that check it.
    pub fn of(function: Read, rules: Vec<Rule>) -> Unit {
        Unit {
            language: Language::of(&function.file),
            file: function.file,
            name: function.name,
            is_final: function.is_final,
            imports: None,
            rules,
            tree: from_neutral(function.tree),
        }
    }
}

/// The unit of a line with what is known about it and a line with its tree.
pub fn read(header: &str, tree: &str) -> Result<Unit, serde_json::Error> {
    let header: Header = serde_json::from_str(&mapped_surrogates(header))?;
    Ok(Unit {
        language: Language::of(&header.file),
        file: header.file,
        name: header.name,
        is_final: header.is_final,
        imports: header.imports,
        rules: header.rules,
        tree: raw::read(&mapped_surrogates(tree))?,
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
