//! The exceptions of a policy: which findings they accept, and which findings tell the reader how to add one.
pub mod names;
pub mod sentence;
#[cfg(test)]
mod tests;

use super::glob::Globs;
use super::rows::{Classification, Row};
use names::{clone_partner, function_name_of, normalize_function_name};
use sentence::{Entry, append, has_sentence};
use serde::Deserialize;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Tools whose name is part of the rule's.
const FULL_NAME_PREFIXES: [&str; 2] = ["custom", "rust-rules"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenEntry {
    rule: String,
    paths: Option<Vec<String>>,
    glob: Option<String>,
    function: Option<String>,
    name: Option<String>,
    packages: Option<Value>,
    #[serde(rename = "reason")]
    _reason: Option<String>,
}

struct Accepted {
    rule: String,
    /// The rule without its tool.
    canonical: String,
    /// An entry for packages is about dependencies: it accepts no finding of a file.
    of_packages: bool,
    globs: Globs,
    function: Option<String>,
    name: Option<String>,
}

fn named(row: &Row) -> Option<Cow<'_, str>> {
    function_name_of(&row.tool, row.symbol.as_deref())
}

#[derive(Default)]
pub struct Exceptions(Vec<Accepted>);

impl Accepted {
    fn new(entry: WrittenEntry) -> Result<Accepted, String> {
        let globs = entry.paths.unwrap_or_else(|| entry.glob.into_iter().collect());
        Ok(Accepted {
            canonical: canonical_rule(&entry.rule).to_string(),
            of_packages: entry.packages.is_some(),
            rule: entry.rule,
            globs: Globs::new(&globs)?,
            function: entry.function.as_deref().map(normalize_function_name),
            name: entry.name,
        })
    }

    fn names_rule(&self, row: &Row) -> bool {
        self.rule == row.rule
            || self
                .rule
                .strip_suffix(&*row.rule)
                .and_then(|prefix| prefix.strip_suffix('/'))
                .is_some_and(|tool| tool == row.tool)
    }

    fn accepts(&self, row: &Row) -> bool {
        let on_path = || {
            self.globs.is_match(&row.path)
                || clone_partner(&row.rule, &row.path, &row.identity)
                    .is_some_and(|partner| self.globs.is_match(partner))
        };
        !self.of_packages
            && self.names_rule(row)
            && on_path()
            && self
                .function
                .as_ref()
                .is_none_or(|wanted| named(row).is_some_and(|name| normalize_function_name(&name) == *wanted))
            && self.name.as_ref().is_none_or(|name| row.symbol.as_ref() == Some(name))
    }
}

impl Exceptions {
    /// The `exceptions` of a policy.
    pub fn read(entries: &Value) -> Result<Exceptions, String> {
        if entries.is_null() {
            return Ok(Exceptions::default());
        }
        let entries = Vec::<WrittenEntry>::deserialize(entries)
            .map_err(|problem| format!("the policy's exceptions cannot be read: {problem}"))?;
        entries
            .into_iter()
            .map(Accepted::new)
            .collect::<Result<_, _>>()
            .map(Exceptions)
    }

    pub fn accept(&self, row: &Row) -> bool {
        self.0.iter().any(|entry| entry.accepts(row))
    }

    /// Whether an entry names the rule and one of the paths, whatever else it says. Rules ask this before they
    /// report.
    pub fn excepts(&self, rule: &str, paths: &[&str]) -> bool {
        self.0
            .iter()
            .any(|entry| entry.canonical == rule && paths.iter().any(|path| entry.globs.is_match(path)))
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Narrowing {
    Function,
    Name,
}

/// The tools that report a rule, whether their findings offer an exception, and what narrows it.
#[derive(Deserialize)]
struct Known {
    tools: Vec<String>,
    #[serde(default)]
    offered: bool,
    narrowed: Option<Narrowing>,
}

#[derive(Deserialize)]
struct RuleTools {
    rules: HashMap<String, Known>,
    prefixes: HashMap<String, Known>,
}

static RULE_TOOLS: LazyLock<RuleTools> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../shared/exceptions/engine/rule-tools.json")).expect("the rules")
});

fn known(rule: &str) -> Option<&'static Known> {
    let prefixed = || {
        RULE_TOOLS
            .prefixes
            .iter()
            .find(|(prefix, _)| rule.starts_with(prefix.as_str()))
    };
    RULE_TOOLS
        .rules
        .get(rule)
        .or_else(|| prefixed().map(|(_, known)| known))
}

/// The rule as entries name it: without the tool that a report prints before it.
pub fn canonical_rule(rule: &str) -> &str {
    match rule.split_once('/') {
        Some((tool, rest))
            if !FULL_NAME_PREFIXES.contains(&tool)
                && known(rest).is_some_and(|known| known.tools.iter().any(|known| known == tool)) =>
        {
            rest
        }
        _ => rule,
    }
}

/// Ends the message of a finding that an exception can accept with the entry to add.
pub fn offer_exception(row: &mut Row) {
    if row.classification != Classification::Enforceable {
        return;
    }
    let Some(known) = known(&row.rule).filter(|known| known.offered && known.tools.contains(&row.tool)) else {
        return;
    };
    if has_sentence(&row.message) {
        return;
    }
    let function = named(row).filter(|_| known.narrowed == Some(Narrowing::Function));
    let entry = Entry {
        rule: &row.rule,
        path: &row.path,
        glob: None,
        function: function.as_deref(),
        name: row
            .symbol
            .as_deref()
            .filter(|_| known.narrowed == Some(Narrowing::Name)),
    };
    row.message = append(&row.message, &entry.sentence());
}
