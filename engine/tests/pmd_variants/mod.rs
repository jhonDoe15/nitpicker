//! Checks which properties of PMD's Java rules the engine reads, by handing it every rule once per property.
#[path = "../handed/mod.rs"]
mod handed;

use crate::pmd_rows::{Fixture, read, tests};
use serde_json::{Value, json};

/// The value of a property that PMD would refuse or read in a way the engine does not.
fn unreadable(value: &str) -> &'static str {
    match value {
        "true" | "false" => "maybe",
        "Required" | "Ignored" | "Unwanted" => "required",
        _ if value.trim().parse::<u32>().is_ok() => "0",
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

/// Checks that a rule goes back to the caller for all files with a property the engine cannot read, and for none with
/// the properties that these rule lists of the fixture set.
pub fn check(fixture: &Fixture, lists: &[&str], files: usize) {
    let folder = tests().join("rules").join(fixture.0);
    let list = |name: &&str| read::<Vec<Value>>(&folder.join(format!("{name}.json")));
    let variants = variants(&lists.iter().map(list).collect::<Vec<_>>().concat());
    let path = std::env::temp_dir().join(format!("nitpicker-{}-{}-rules.json", fixture.0, std::process::id()));
    std::fs::write(&path, json!(variants).to_string()).expect("rules");
    let handed = handed::handed_back(&fixture.report(&path, "variants"), "");
    let _ = std::fs::remove_file(&path);
    for variant in &variants {
        let name = variant["name"].as_str().expect("name");
        let found = handed.iter().filter(|(_, rule)| rule == name).count();
        assert_eq!(found, if name.ends_with(" refused") { files } else { 0 }, "{name}");
    }
}
