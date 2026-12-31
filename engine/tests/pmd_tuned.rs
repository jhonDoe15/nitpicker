//! PMD's rules on comments, names, the order and shape of members, `final`, and large or coupled classes, at their
//! defaults and with the properties a ruleset sets. `expected/tuned/` holds what PMD reported, written by
//! `parity/pmd-coded-expected.py`.
mod handed;
mod pmd_rows;

use pmd_rows::{Fixture, read, tests};
use serde_json::{Value, json};

const FIXTURE: Fixture = Fixture("tuned");
/// The files of the fixture.
const FILES: usize = 47;

#[test]
fn tuned_rules_report_what_pmd_reports_with_their_properties_set() {
    for name in ["set", "off"] {
        assert_eq!(FIXTURE.found(name), FIXTURE.expected(name), "{name}");
    }
}

/// PMD takes `label()` for an override of the static method of an interface, listed as a known upstream bug in
/// `docs/internals/engine/java.md`.
#[test]
fn tuned_rules_report_what_pmd_reports_at_the_defaults_but_for_its_bug() {
    let mut right = FIXTURE.expected("defaults");
    let message = "Public method and constructor comments are required";
    right.push((
        "Overrides.java".into(),
        "CommentRequired".into(),
        2,
        116,
        message.into(),
    ));
    right.sort();
    assert_eq!(FIXTURE.found("defaults"), right);
}

/// The value of a property that PMD would refuse or read in a way the engine does not.
fn unreadable(value: &str) -> &'static str {
    match value {
        "true" | "false" => "maybe",
        "Required" | "Ignored" | "Unwanted" => "required",
        _ if value.parse::<u32>().is_ok() => "0",
        _ if value.contains("//") => "{",
        _ if value.contains(['\\', '[', '(']) || value == "e" => "(?<=a",
        _ => "a,,b",
    }
}

/// Every rule once per property with the value it has and once with an unreadable one, each under a name that says so.
fn variants(set: &[Value]) -> Vec<Value> {
    let named = |rule: &Value, property: &str, written: &str, value: &str| {
        let mut variant = rule.clone();
        variant["name"] = json!(format!("{} {property} {written}", rule["name"].as_str().expect("name")));
        variant["properties"] = json!({ property: { "type": "", "value": value } });
        variant["vouch"] = json!(true);
        variant
    };
    let of_rule = |rule: &Value| {
        let properties = rule["properties"].as_object().expect("properties").iter();
        let read = properties.flat_map(|(property, written)| {
            let value = written["value"].as_str().expect("value");
            let refused = named(rule, property, "refused", unreadable(value));
            [named(rule, property, "read", value), refused]
        });
        read.chain([named(rule, "unknown", "refused", "true")])
            .collect::<Vec<Value>>()
    };
    set.iter().flat_map(of_rule).collect()
}

#[test]
fn a_property_the_engine_does_not_read_hands_the_rule_back() {
    let lists = ["set", "off"].map(|list| read::<Vec<Value>>(&tests().join(format!("rules/tuned/{list}.json"))));
    let variants = variants(&lists.concat());
    let path = std::env::temp_dir().join(format!("nitpicker-tuned-{}-rules.json", std::process::id()));
    std::fs::write(&path, json!(variants).to_string()).expect("rules");
    let handed = handed::handed_back(&FIXTURE.report(&path, "variants"), "");
    let _ = std::fs::remove_file(&path);
    for variant in &variants {
        let name = variant["name"].as_str().expect("name");
        let files = handed.iter().filter(|(_, rule)| rule == name).count();
        assert_eq!(files, if name.ends_with(" refused") { FILES } else { 0 }, "{name}");
    }
}
