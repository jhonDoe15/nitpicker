//! The exceptions of a policy that lift a rule of the lint: each is an entry that turns the rule off for its paths.
use super::json::Json;
use super::{Entry, Scope};
use crate::typescript::lint_config::Ordered;
use rustc_hash::FxHashSet;
use serde::Deserialize;

/// The name by which nitpicker finds the entries of exceptions again.
const NAME: &str = "nitpicker/rule-exception";

/// An exception for a rule of the lint. Those for other tools are not among them.
#[derive(Deserialize)]
pub struct Lifted {
    rule: String,
    paths: Vec<String>,
}

fn plugin_of(rule: &str) -> Option<&str> {
    rule.rsplit_once('/').map(|(plugin, _)| plugin)
}

fn unknown(rules: &[String]) -> String {
    format!(
        "nitpicker.config.json \"exceptions\" name unknown rules: {}. Only rules nitpicker runs, or rules the project \
         ESLint config adds when tools.eslint.precedence lists \"project\", can be lifted: check the spelling.",
        rules.join(", ")
    )
}

/// The rules for kinds of projects that this one is not.
#[derive(Default)]
pub struct Scopes(FxHashSet<String>);

impl Scopes {
    pub fn leave_out<'r>(&mut self, rules: impl Iterator<Item = &'r String>) {
        self.0.extend(rules.cloned());
    }

    /// The entries for the exceptions. One for a rule that this project's lint does not have is a mistake, unless
    /// the rule is for another kind of project. `known` holds the rules of the plugins; without it, the project's
    /// own lint config can add any rule, which its reader checks.
    pub fn lifted(
        &self,
        exceptions: Vec<Lifted>,
        entries: &[Entry],
        known: Option<&FxHashSet<&str>>,
    ) -> Result<Vec<Entry>, String> {
        let configured = configured(entries);
        let plugins: FxHashSet<&str> = configured.iter().filter_map(|rule| plugin_of(rule)).collect();
        let has_rule = |rule: &str, known: &FxHashSet<&str>| {
            configured.contains(rule)
                || known.contains(rule) && plugin_of(rule).is_some_and(|plugin| plugins.contains(plugin))
        };
        let (lifted, others): (Vec<_>, Vec<_>) = exceptions
            .into_iter()
            .filter(|lifted| configured.contains(lifted.rule.as_str()) || !self.0.contains(&lifted.rule))
            .partition(|lifted| known.is_none_or(|known| has_rule(&lifted.rule, known)));
        if !others.is_empty() {
            let missing: Vec<String> = others.into_iter().map(|lifted| lifted.rule).collect();
            return Err(unknown(&missing));
        }
        Ok(lifted.into_iter().map(entry).collect())
    }
}

fn configured(entries: &[Entry]) -> FxHashSet<&str> {
    let rules = entries.iter().flat_map(|entry| &entry.rules.0);
    rules.map(|(rule, _)| rule.as_str()).collect()
}

/// The entries for the exceptions that lift a rule of these entries.
pub fn of_rules(exceptions: Vec<Lifted>, entries: &[Entry]) -> Vec<Entry> {
    let configured = configured(entries);
    let lifted = exceptions
        .into_iter()
        .filter(|lifted| configured.contains(lifted.rule.as_str()));
    lifted.map(entry).collect()
}

fn entry(lifted: Lifted) -> Entry {
    Entry {
        name: Some(NAME.to_string()),
        scope: Scope {
            files: Some(lifted.paths.into_iter().map(Json::Text).collect()),
            ..Scope::default()
        },
        rules: Ordered(vec![(lifted.rule, Json::from("off"))]),
        ..Entry::default()
    }
}
