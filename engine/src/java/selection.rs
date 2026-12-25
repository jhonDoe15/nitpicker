//! What `--rules` selects in a Java run. Besides the engine's own rules and the groups (`_ErrorProne`,
//! `_SpotBugs`, `_XPath`, ...), it takes the names of the checks inside the groups: an Error Prone check, a SpotBugs
//! pattern or a rule of the `--xpath-rules` file runs its group narrowed to the names given. A group named as a
//! whole runs whole, unless `--errorprone-only`, `--spotbugs-only` or `--xpath-only` narrows it. A name that is
//! both an engine rule and a check (`ParameterName`) runs the engine rule; the setting of the group runs the check.
use crate::engine::request::Request;
use std::collections::BTreeMap;

/// The groups whose members `--rules` can name, with the setting that narrows each.
const GROUPS: &[(&str, &str)] = &[
    ("_ErrorProne", "--errorprone-only"),
    ("_SpotBugs", "--spotbugs-only"),
    ("_XPath", "--xpath-only"),
];

/// The members of a group, for `--rules` and `list-rules`.
pub fn members(group: &str, request: &Request) -> Vec<String> {
    match group {
        "_ErrorProne" => super::errorprone::check_names().map(String::from).collect(),
        "_SpotBugs" => super::spotbugs::patterns().map(String::from).collect(),
        "_XPath" => super::pmd::rules::listed(request)
            .into_iter()
            .map(|(name, _)| name)
            .collect(),
        _ => Vec::new(),
    }
}

/// The rule ids the runner selects for the names of `--rules`, with the members it named of each group for the
/// request's `named`, or the names that are no rule, check or pattern.
pub fn resolve(
    names: &[String],
    rule_ids: &[&'static str],
    request: &Request,
) -> Result<(Vec<String>, BTreeMap<&'static str, Vec<String>>), Vec<String>> {
    let members: Vec<(&'static str, Vec<String>)> = GROUPS
        .iter()
        .map(|(group, _)| (*group, members(group, request)))
        .collect();
    let mut ids: Vec<String> = Vec::new();
    let mut named: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut unknown = Vec::new();
    for name in names {
        if rule_ids.contains(&name.as_str()) {
            ids.push(name.clone());
            continue;
        }
        let groups: Vec<&'static str> = members
            .iter()
            .filter(|(_, names)| names.contains(name))
            .map(|(group, _)| *group)
            .collect();
        if groups.is_empty() {
            unknown.push(name.clone());
        }
        for group in groups {
            named.entry(group).or_default().push(name.clone());
            ids.push(group.to_string());
        }
    }
    named.retain(|group, _| !names.iter().any(|name| name == group));
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    if unknown.is_empty() {
        Ok((ids, named))
    } else {
        Err(unknown)
    }
}

/// The names a group is narrowed to: its setting, and the members `--rules` named. `None`: every member.
pub fn of(request: &Request, group: &str) -> Option<Vec<String>> {
    let setting = GROUPS
        .iter()
        .find(|(name, _)| *name == group)
        .and_then(|(_, flag)| request.names(flag));
    let named = request.named.get(group).cloned();
    match (setting, named) {
        (None, None) => None,
        (setting, named) => Some(
            setting
                .into_iter()
                .flatten()
                .chain(named.into_iter().flatten())
                .collect(),
        ),
    }
}
