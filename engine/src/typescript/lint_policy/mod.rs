//! The lint config of a project without one of its own: `policy.json` holds its entries, in ESLint's order, and says
//! which projects they are for. A project's values fill it in; the answer is the config as data that
//! `typescript-lint-plan` reads.
mod dialect;
mod exceptions;
mod json;
mod rules;
mod template;
#[cfg(test)]
mod tests;
mod values;

use super::lint_config::Ordered;
use exceptions::{Lifted, Scopes};
use json::Json;
use rules::{Rules, rules_for};
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use template::Values;
use template::condition::holds;

const POLICY: &str = include_str!("policy.json");
/// The few rules of the coding-standards check, which no comment turns off.
const CODING_STANDARDS: &str = include_str!("coding-standards.json");
/// The tsconfig file of the preset, which the typed entries name.
const TSCONFIG: &str = "tsconfig.quality.json";

/// What Node tells about a project: its policy file, and the values that only Node works out so far.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Asked {
    policy: Option<PathBuf>,
    #[serde(default)]
    values: Ordered<Json>,
    exceptions: Vec<Lifted>,
    #[serde(default)]
    emits_decorator_metadata: bool,
    /// Whether it is about the coding-standards check instead of the lint. That needs no values from Node.
    #[serde(default)]
    coding_standards: bool,
}

#[derive(Deserialize)]
struct Policy {
    #[serde(default)]
    lists: Ordered<Json>,
    #[serde(default)]
    globals: Ordered<Ordered<Json>>,
    /// The conditions whose rules an exception may name in a project without them.
    #[serde(default)]
    scopes: Vec<String>,
    entries: Vec<Written>,
}

/// An entry as the policy writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    name: Option<String>,
    /// The condition a project must fulfil to have the entry.
    when: Option<String>,
    /// The list with an item for each copy of the entry; the item's fields are values of that copy.
    each: Option<String>,
    files: Option<Json>,
    ignores: Option<Json>,
    #[serde(default)]
    no_inline_config: bool,
    /// Whether its files are parsed with types.
    #[serde(default)]
    typed: bool,
    /// Names of sets under `globals`.
    globals: Option<Json>,
    settings: Option<Json>,
    #[serde(default)]
    rules: Ordered<Json>,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Scope {
    files: Option<Vec<Json>>,
    ignores: Option<Vec<Json>>,
    only_ignores: bool,
}

/// An entry of the config as data.
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Entry {
    name: Option<String>,
    scope: Scope,
    rules: Ordered<Json>,
    settings: Option<Json>,
    globals: Ordered<Json>,
    no_inline_config: Option<bool>,
    projects: Option<[&'static str; 1]>,
    tsconfig_root: Option<&'static str>,
}

impl Entry {
    /// Whether it can be for a file at all: one with an empty list of files is for none.
    fn takes_files(&self) -> bool {
        self.scope.files.as_ref().is_none_or(|files| !files.is_empty())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    entries: Vec<Entry>,
    accepted: Ordered<Json>,
    rules: Rules,
    metadata_projects: Vec<[&'static str; 2]>,
}

fn list_of(value: Option<Json>) -> Result<Option<Vec<Json>>, String> {
    match value {
        None => Ok(None),
        Some(Json::List(items)) => Ok(Some(items)),
        Some(_) => Err("the lint policy wants files and ignores as lists".to_string()),
    }
}

impl Policy {
    fn globals_named(&self, names: Option<Json>) -> Result<Ordered<Json>, String> {
        let names = match names {
            None => return Ok(Ordered::default()),
            Some(Json::List(names)) => names,
            Some(name) => vec![name],
        };
        let mut globals = Vec::new();
        for name in names.iter().filter_map(Json::text) {
            let set = self.globals.0.iter().find(|(known, _)| known == name);
            let (_, set) = set.ok_or_else(|| format!("the lint policy has no globals {name}"))?;
            globals.extend_from_slice(&set.0);
        }
        Ok(Ordered(globals))
    }

    fn entry(&self, written: &Written, values: &Values) -> Result<Entry, String> {
        let filled = |value: &Option<Json>| value.as_ref().map_or(Ok(None), |value| values.filled(value));
        let rules = values.filled(&Json::Object(written.rules.clone()))?;
        let scope = Scope {
            files: list_of(filled(&written.files)?)?,
            ignores: list_of(filled(&written.ignores)?)?,
            only_ignores: written.files.is_none() && written.rules.0.is_empty() && written.ignores.is_some(),
        };
        Ok(Entry {
            name: written.name.clone(),
            scope,
            rules: match rules {
                Some(Json::Object(rules)) => rules,
                _ => Ordered::default(),
            },
            settings: filled(&written.settings)?,
            globals: self.globals_named(filled(&written.globals)?)?,
            no_inline_config: written.no_inline_config.then_some(true),
            projects: written.typed.then_some([TSCONFIG]),
            tsconfig_root: written.typed.then_some(""),
        })
    }

    fn entries(&self, values: &Values) -> Result<Vec<Entry>, String> {
        let mut entries = Vec::new();
        for written in &self.entries {
            if let Some(condition) = &written.when
                && !holds(condition, values)?
            {
                continue;
            }
            let Some(each) = &written.each else {
                entries.push(self.entry(written, values)?);
                continue;
            };
            for item in values.list(each)? {
                let Json::Object(fields) = item else {
                    return Err(format!("the lint policy wants objects as {each}"));
                };
                let mut own = values.clone();
                own.add(fields);
                entries.push(self.entry(written, &own)?);
            }
        }
        Ok(entries)
    }

    /// The rules of the entries for projects of another kind, such as those of React in a project without it.
    fn scopes(&self, values: &Values) -> Result<Scopes, String> {
        let mut scopes = Scopes::default();
        for written in &self.entries {
            let Some(condition) = &written.when else { continue };
            let is_scope = self
                .scopes
                .iter()
                .any(|scope| condition.split(" & ").any(|name| name == scope));
            if is_scope && !holds(condition, values)? {
                scopes.leave_out(written.rules.0.iter().map(|(rule, _)| rule));
            }
        }
        Ok(scopes)
    }
}

fn unread(problem: serde_json::Error) -> String {
    format!("the lint policy of the engine does not read: {problem}")
}

/// The coding standards of a project: the entries, then its exceptions for their rules.
fn standards_of(root: &Path, asked: Asked) -> Result<Config, String> {
    let policy: Policy = serde_json::from_str(CODING_STANDARDS).map_err(unread)?;
    let project = values::project(root, asked.policy.as_deref())?;
    let mut entries = policy.entries(&project.values)?;
    entries.extend(exceptions::of_rules(asked.exceptions, &entries));
    entries.retain(Entry::takes_files);
    Ok(Config {
        entries,
        accepted: Ordered::default(),
        rules: rules_for(None).map_err(unread)?,
        metadata_projects: Vec::new(),
    })
}

fn config_of(root: &Path, asked: &str) -> Result<Config, String> {
    let bad = |problem: serde_json::Error| format!("the engine is older than this nitpicker: bad request: {problem}");
    let asked: Asked = serde_json::from_str(asked).map_err(bad)?;
    if asked.coding_standards {
        return standards_of(root, asked);
    }
    let policy: Policy = serde_json::from_str(POLICY).map_err(unread)?;
    let project = values::project(root, asked.policy.as_deref())?;
    let rules = rules_for(project.runner.as_deref()).map_err(unread)?;
    let mut values = project.values;
    values.add(&policy.lists);
    values.add(&asked.values);
    values::derive(&mut values)?;
    let mut entries = policy.entries(&values)?;
    if project.is_javascript {
        entries = entries.into_iter().flat_map(dialect::entries).collect();
    }
    let known: FxHashSet<&str> = rules.0.iter().map(|(rule, _)| rule.as_str()).collect();
    let known = (!project.adds_rules).then_some(&known);
    let scopes = policy.scopes(&values)?;
    let lifted = scopes.lifted(asked.exceptions, &entries, known)?;
    entries.extend(lifted);
    entries.retain(Entry::takes_files);
    Ok(Config {
        entries,
        accepted: Ordered::default(),
        rules,
        metadata_projects: if asked.emits_decorator_metadata {
            vec![["", TSCONFIG]]
        } else {
            Vec::new()
        },
    })
}

/// The lint config of a project, as the data `typescript-lint-plan` reads.
pub fn config(root: &Path, asked: &str) -> Result<String, String> {
    serde_json::to_string(&config_of(root, asked)?).map_err(unread)
}

/// The entries of the config alone, for ESLint itself.
pub fn entries(root: &Path, asked: &str) -> Result<String, String> {
    serde_json::to_string(&config_of(root, asked)?.entries).map_err(unread)
}
