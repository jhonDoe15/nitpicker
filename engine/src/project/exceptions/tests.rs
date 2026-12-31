//! The cases that `shared/exceptions` answers too.
use super::names::{clone_partner, function_name_of, normalize_function_name};
use super::sentence::{Entry, append, escape_glob, has_sentence};
use super::{Exceptions, WrittenEntry, canonical_rule};
use crate::project::rows::Row;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Finding {
    tool: String,
    rule: String,
    path: String,
    identity: String,
    symbol: Option<String>,
}

#[derive(Deserialize)]
struct Offered {
    rule: String,
    path: String,
    function: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Route {
    entry: Offered,
    sentence: String,
}

#[derive(Deserialize)]
struct Appended {
    message: String,
    text: String,
    routed: bool,
}

#[derive(Deserialize)]
struct Partner {
    finding: Finding,
    partner: Option<String>,
}

#[derive(Deserialize)]
struct Subject {
    tool: String,
    symbol: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Accepting {
    entry: Value,
    accepts: Vec<Finding>,
    leaves: Vec<Finding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Excepted {
    entries: Value,
    rule: String,
    paths: Vec<String>,
    is_excepted: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cases {
    canonical: BTreeMap<String, String>,
    excepted: Vec<Excepted>,
    keys: Vec<String>,
    function_names: BTreeMap<String, String>,
    globs: BTreeMap<String, String>,
    routes: Vec<Route>,
    appended: Vec<Appended>,
    partners: Vec<Partner>,
    subjects: Vec<Subject>,
    accepted: Vec<Accepting>,
}

fn cases() -> Cases {
    let text = include_str!("../../../../shared/exceptions/engine/exception-cases.json");
    serde_json::from_str(text).expect("exception cases")
}

fn row(finding: &Finding) -> Row {
    let mut row = Row::enforceable(&finding.rule, &finding.path, &finding.identity, "");
    row.tool.clone_from(&finding.tool);
    row.symbol.clone_from(&finding.symbol);
    row
}

#[test]
fn knows_every_key_of_an_entry() {
    let value = |key: &str| match key {
        "paths" | "packages" => json!(["a"]),
        _ => json!("a"),
    };
    let mut entry: BTreeMap<String, Value> = cases().keys.into_iter().map(|key| (key.clone(), value(&key))).collect();
    let read = |entry: &BTreeMap<String, Value>| WrittenEntry::deserialize(json!(entry)).is_ok();
    assert!(read(&entry));
    entry.insert("another".to_string(), json!("a"));
    assert!(!read(&entry));
}

#[test]
fn compares_function_names_without_their_parameters() {
    for (name, normalized) in cases().function_names {
        assert_eq!(normalize_function_name(&name), normalized, "{name:?}");
    }
}

#[test]
fn writes_a_path_as_a_glob() {
    for (path, glob) in cases().globs {
        assert_eq!(escape_glob(&path), glob);
    }
}

#[test]
fn words_the_entry_that_would_accept_a_finding() {
    for Route { entry, sentence } in cases().routes {
        let offered = Entry {
            rule: &entry.rule,
            path: &entry.path,
            glob: None,
            function: entry.function.as_deref(),
            name: entry.name.as_deref(),
        };
        assert_eq!(offered.sentence(), sentence);
    }
}

#[test]
fn appends_a_sentence() {
    for Appended { message, text, routed } in cases().appended {
        assert_eq!(append(&message, "Next."), text, "{message:?}");
        assert_eq!(has_sentence(&message), routed, "{message:?}");
    }
}

#[test]
fn reads_the_other_file_of_a_clone() {
    for Partner { finding, partner } in cases().partners {
        let found = clone_partner(&finding.rule, &finding.path, &finding.identity);
        assert_eq!(found, partner.as_deref(), "{}", finding.identity);
    }
}

#[test]
fn names_the_function_of_a_finding() {
    for Subject { tool, symbol, name } in cases().subjects {
        assert_eq!(
            function_name_of(&tool, Some(&symbol)).as_deref(),
            name.as_deref(),
            "{symbol}"
        );
    }
}

#[test]
fn accepts_what_an_entry_names() {
    for Accepting { entry, accepts, leaves } in cases().accepted {
        let exceptions = Exceptions::read(&json!([entry])).expect("exceptions");
        assert!(
            accepts.iter().all(|finding| exceptions.accept(&row(finding))),
            "{entry} accepts"
        );
        assert!(
            !leaves.iter().any(|finding| exceptions.accept(&row(finding))),
            "{entry} leaves"
        );
    }
}

#[test]
fn drops_the_tool_before_a_rule() {
    for (rule, canonical) in cases().canonical {
        assert_eq!(canonical_rule(&rule), canonical, "{rule}");
    }
}

#[test]
fn excepts_a_rule_in_one_of_several_paths() {
    for case in cases().excepted {
        let exceptions = Exceptions::read(&case.entries).expect("exceptions");
        let paths: Vec<&str> = case.paths.iter().map(String::as_str).collect();
        assert_eq!(
            exceptions.excepts(&case.rule, &paths),
            case.is_excepted,
            "{} {paths:?}",
            case.rule
        );
    }
}
