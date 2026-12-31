//! What the rules over a whole project read, whatever its language: which definitions each module has, and which
//! names modules take from each other. `docs/internals/shared/facts.md` describes the lists.
pub mod collisions;
pub mod copies;
pub mod siblings;
mod similarity;
#[cfg(test)]
mod tests;

use super::exceptions::Exceptions;
use super::exceptions::sentence::Entry;
use super::identity::hash;
use super::rows::Row;
use crate::engine::collation::locale_compare;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const WHOLE: &str = "*";
const LISTED: usize = 3;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Production,
    Test,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Module {
    pub file: String,
    pub role: Role,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Package {
    /// The folder of the package, empty for the project's own.
    pub root: String,
}

/// A name one module takes from another, with the name it has here when that is another one.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Name {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Import {
    pub from: String,
    pub to: String,
    pub names: Vec<Name>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reexport: bool,
    /// It may not run, as a `require` in a branch.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub conditional: bool,
    /// It names the module without importing it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reference: bool,
    #[serde(skip)]
    pub role: Role,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Definition {
    pub name: String,
    /// Tells declarations of one name apart, such as the overloads of a method.
    pub qualifier: Option<String>,
    pub kind: Cow<'static, str>,
    pub line: usize,
    pub lines: Option<usize>,
    pub exported: bool,
    /// The names it is exported by, when they are not its own.
    pub export_names: Option<Vec<String>>,
    pub tokens: Vec<String>,
    /// The tokens without those that exist only for the type system, for a comparison with a baseline.
    pub untyped_tokens: Option<Vec<String>>,
    pub text: Option<String>,
    /// Two definitions with one key are the same code that reads the same things.
    pub key: Option<String>,
    pub size: Option<usize>,
    pub literal: bool,
    pub used_locally: bool,
    /// A framework or a caller outside the project uses it.
    pub entry: bool,
    pub overloads: bool,
    #[serde(skip)]
    pub is_used: bool,
}

/// A definition of a list for the whole project.
#[derive(Clone, Debug, Deserialize)]
pub struct Listed {
    pub file: String,
    pub package: Option<String>,
    #[serde(flatten)]
    pub definition: Definition,
}

/// The definitions of a production module.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub path: String,
    pub package: String,
    pub definitions: Vec<Definition>,
}

impl Definition {
    /// What messages and identities call it.
    pub fn label(&self) -> &str {
        self.qualifier.as_deref().unwrap_or(&self.name)
    }

    pub fn exports(&self) -> &[String] {
        match &self.export_names {
            Some(names) => names,
            None if self.exported => std::slice::from_ref(&self.name),
            None => &[],
        }
    }

    pub fn is_exported(&self) -> bool {
        !self.exports().is_empty()
    }

    pub fn code(&self) -> Cow<'_, str> {
        match &self.text {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(self.tokens.join(" ")),
        }
    }

    pub fn size(&self) -> usize {
        self.size.unwrap_or(self.tokens.len())
    }

    pub fn key(&self) -> Cow<'_, str> {
        match &self.key {
            Some(key) => Cow::Borrowed(key),
            None => Cow::Owned(hash(&self.code())),
        }
    }
}

/// Marks each import with the role of the module it is in.
pub fn mark_roles(imports: &mut [Import], modules: &[Module]) {
    let roles: HashMap<&str, Role> = modules.iter().map(|module| (&*module.file, module.role)).collect();
    for import in imports {
        import.role = roles.get(&*import.from).copied().unwrap_or_default();
    }
}

/// Marks the definitions that code of the project reads. What only tests read counts as not used.
pub fn mark_used(sources: &mut [Source], imports: &[Import]) {
    let mut taken: HashMap<&str, HashSet<&str>> = HashMap::new();
    for import in imports
        .iter()
        .filter(|import| import.role != Role::Test && import.from != import.to)
    {
        let names = import.names.iter().map(|name| name.name.as_str());
        taken.entry(&import.to).or_default().extend(names);
    }
    for source in sources {
        let taken = taken.get(source.path.as_str());
        let is_taken = |name: &str| taken.is_some_and(|names| names.contains(name));
        for definition in &mut source.definitions {
            definition.is_used =
                definition.used_locally || is_taken(WHOLE) || definition.exports().iter().any(|name| is_taken(name));
        }
    }
}

/// The production modules that have definitions, in the order their first one is listed.
pub fn sources(listed: Vec<Listed>, modules: &[Module], packages: &[Package]) -> Vec<Source> {
    let tests: HashSet<&str> = (modules.iter())
        .filter(|module| module.role == Role::Test)
        .map(|module| module.file.as_str())
        .collect();
    let holds = |root: &str, file: &str| {
        root.is_empty()
            || file
                .strip_prefix(root)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let package_of = |file: &str| {
        let around = packages.iter().filter(|package| holds(&package.root, file));
        around
            .max_by_key(|package| package.root.len())
            .map_or_default(|package| package.root.clone())
    };
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut found: Vec<Source> = Vec::new();
    for Listed {
        file,
        package,
        definition,
    } in listed
    {
        if tests.contains(file.as_str()) {
            continue;
        }
        let place = *places.entry(file.clone()).or_insert_with(|| {
            found.push(Source {
                package: package.unwrap_or_else(|| package_of(&file)),
                path: file,
                definitions: Vec::new(),
            });
            found.len() - 1
        });
        found[place].definitions.push(definition);
    }
    found
}

/// What a rule says about a definition, and what to do about it.
struct Said<'s> {
    rule: &'static str,
    identity: String,
    text: String,
    form: &'s str,
}

fn finding(path: &str, said: Said) -> Row {
    let Said {
        rule,
        identity,
        text,
        form,
    } = said;
    let entry = Entry {
        rule,
        path,
        ..Entry::default()
    };
    let message = format!("{text} {form} {}", entry.sentence());
    Row::enforceable(rule, path, identity, message).allowed_form(form)
}

fn listed(paths: &[&str]) -> String {
    let named = paths[..paths.len().min(LISTED)].join(", ");
    match paths.len().saturating_sub(LISTED) {
        0 => named,
        rest => format!("{named} and {rest} more"),
    }
}

/// Each finding once, by rule, path and identity, in the order findings are listed in.
pub fn unique(rows: Vec<Row>) -> Vec<Row> {
    let mut seen = HashSet::new();
    let mut rows: Vec<Row> = (rows.into_iter())
        .filter(|row| seen.insert((row.rule.clone(), row.path.clone(), row.identity.clone())))
        .collect();
    rows.sort_by(|left, right| {
        locale_compare(&left.path, &right.path)
            .then_with(|| locale_compare(&left.rule, &right.rule))
            .then_with(|| locale_compare(&left.identity, &right.identity))
    });
    rows
}

/// What the rules over definitions need besides the definitions.
pub struct Context<'c> {
    pub exceptions: &'c Exceptions,
    /// Whether copies in different packages are compared, by the rule for definitions and the one for edits.
    pub duplicates_across_packages: bool,
    pub siblings_across_packages: bool,
}
