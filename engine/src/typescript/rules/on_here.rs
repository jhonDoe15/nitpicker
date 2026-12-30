//! Which rules of a call are on for a file. A call names every rule that is on for any of its files; the `rules=`
//! setting of a file names those that are on there, and the others neither run on it nor report on it.
use super::{Reported, Rule, known, reported_name, typed};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::LazyLock;

/// The setting of a file that names its rules.
const SETTING: &str = "rules=";

/// The names each rule function answers for, by its address.
static NAMES: LazyLock<FxHashMap<usize, Vec<&'static str>>> = LazyLock::new(|| {
    let mut names = FxHashMap::<usize, Vec<&'static str>>::default();
    let parts = typed::TYPED_PARTS.iter().chain(typed::PROBES).copied();
    for (name, rule) in known().chain(parts) {
        names.entry(rule as usize).or_default().push(name);
    }
    names
});

/// The names and functions of a file's rules.
pub struct OnHere {
    pub names: Vec<&'static str>,
    pub rules: Vec<Rule>,
    off: FxHashSet<String>,
}

/// Rows that a caller asks for beside the rules of its config, so that no config has them on or off.
fn is_probe(name: &str) -> bool {
    typed::PROBES.iter().any(|(probe, _)| *probe == name)
}

impl OnHere {
    /// The rules of the call that are on for a file with these settings; `None` when the settings name no rules, so
    /// that every rule of the call is on.
    pub fn of(settings: &[super::Setting], selected: &[&'static str], rules: &[Rule]) -> Option<OnHere> {
        let named = settings.iter().find_map(|setting| setting.strip_prefix(SETTING))?;
        let named: FxHashSet<&str> = named.split(',').collect();
        let is_on = |name: &str| named.contains(name) || is_probe(name);
        let (names, off): (Vec<&'static str>, Vec<&'static str>) =
            selected.iter().copied().partition(|name| is_on(name));
        let runs = |rule: &&Rule| {
            NAMES
                .get(&(**rule as usize))
                .is_none_or(|names| names.iter().any(|name| is_on(name)))
        };
        Some(OnHere {
            names,
            rules: rules.iter().filter(runs).copied().collect(),
            off: off.into_iter().map(reported_name).collect(),
        })
    }

    /// The findings without those of rules that share a function with a rule of the file but are off for it.
    pub fn kept(&self, mut findings: Vec<Reported>) -> Vec<Reported> {
        findings.retain(|reported| !self.off.contains(&reported.finding.rule));
        findings
    }
}

#[cfg(test)]
#[path = "on_here_tests.rs"]
mod tests;
