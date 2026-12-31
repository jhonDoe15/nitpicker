//! Small graphs against what dependency-cruiser reports on them.
use super::violations;
use crate::typescript::import_graph::config::options::Options;
use crate::typescript::import_graph::config::patterns::Patterns;
use crate::typescript::import_graph::config::rules::RuleSet;
use crate::typescript::import_graph::walk::dependencies::Dependency;
use crate::typescript::import_graph::walk::{Graph, Module};
use serde_json::{Value, json};
use std::path::Path;

fn module(source: &str, targets: &[&str]) -> Module {
    let dependency = |target: &&str| -> Dependency {
        let kinds = if target.starts_with('@') {
            json!(["local", "type-only", "import"])
        } else {
            json!(["local", "import"])
        };
        let target = target.trim_start_matches('@');
        serde_json::from_value(json!({
            "module": format!("./{target}"), "resolved": target, "moduleSystem": "es6", "dynamic": false,
            "dependencyTypes": kinds,
        }))
        .expect("a dependency")
    };
    Module {
        source: source.to_string(),
        dependencies: targets.iter().map(dependency).collect(),
    }
}

/// The violations as `rule: from > to`, each with the names of its cycle or way.
fn found(modules: &[(&str, &[&str])], config: Value) -> Vec<String> {
    let graph = Graph {
        modules: modules
            .iter()
            .map(|(source, targets)| module(source, targets))
            .collect(),
        handed_over: Vec::new(),
    };
    let config = config.as_object().expect("a config").clone();
    let mut options = config
        .get("options")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    options.insert("preserveSymlinks".to_string(), json!(true));
    options.insert("tsPreCompilationDeps".to_string(), json!("specify"));
    let options = Options::read(&options, &[".ts".to_string()]).unwrap_or_else(|reason| panic!("{reason}"));
    let rules = RuleSet::read(&config).unwrap_or_else(|reason| panic!("{reason}"));
    let patterns = Patterns::default();
    let violations = violations(&graph, &rules, &options, (&patterns, Path::new("/p"))).expect("violations");
    let written = |violation: &Value| {
        let text = |name: &str| violation[name].as_str().unwrap_or_default().to_string();
        let steps = violation["cycle"].as_array().or(violation["via"].as_array());
        let steps: Vec<&str> = steps
            .into_iter()
            .flatten()
            .filter_map(|step| step["name"].as_str())
            .collect();
        let rule = violation["rule"]["name"].as_str().unwrap_or_default();
        format!("{rule}: {} > {} [{}]", text("from"), text("to"), steps.join(" "))
    };
    let violations = serde_json::to_value(violations).expect("JSON");
    violations.as_array().expect("a list").iter().map(written).collect()
}

const RING: &[(&str, &[&str])] = &[
    ("a.ts", &["b.ts"]),
    ("b.ts", &["c.ts"]),
    ("c.ts", &["a.ts", "d.ts"]),
    ("d.ts", &[]),
];

#[test]
fn a_cycle_is_told_once() {
    let rule = json!({ "forbidden": [{ "name": "ring", "from": {}, "to": { "circular": true } }] });
    assert_eq!(found(RING, rule), ["ring: a.ts > b.ts [b.ts c.ts a.ts]"]);
}

#[test]
fn a_cycle_has_to_lead_through_what_the_rule_names() {
    let modules: &[(&str, &[&str])] = &[("a.ts", &["@b.ts"]), ("b.ts", &["a.ts"])];
    let rule = |via: Value| {
        let to = json!({ "circular": true, "viaOnly": via });
        json!({ "forbidden": [{ "name": "ring", "from": {}, "to": to }] })
    };
    assert_eq!(
        found(modules, rule(json!({ "dependencyTypesNot": ["type-only"] }))),
        Vec::<String>::new()
    );
    assert_eq!(found(modules, rule(json!({ "path": "^[ab]" }))).len(), 1);
    assert_eq!(found(modules, rule(json!("^a"))), Vec::<String>::new());
}

#[test]
fn what_is_reached_is_told_with_the_way_there() {
    let rule = |reachable: bool| {
        let to = json!({ "path": "^d", "reachable": reachable });
        json!({ "forbidden": [{ "name": "far", "from": { "path": "^a" }, "to": to }] })
    };
    assert_eq!(found(RING, rule(true)), ["far: a.ts > d.ts [b.ts c.ts d.ts]"]);
    assert_eq!(found(RING, rule(false)), Vec::<String>::new());
    let apart: &[(&str, &[&str])] = &[("a.ts", &[]), ("d.ts", &[])];
    assert_eq!(found(apart, rule(false)), ["far: d.ts > d.ts []"]);
}

#[test]
fn rules_about_modules_count_what_leads_to_them() {
    let modules: &[(&str, &[&str])] = &[("a.ts", &["b.ts"]), ("b.ts", &[]), ("c.ts", &[])];
    let orphan = json!({ "forbidden": [{ "name": "alone", "from": { "orphan": true }, "to": {} }] });
    assert_eq!(found(modules, orphan), ["alone: c.ts > c.ts []"]);
    let used = json!({ "name": "used", "module": { "path": "^[bc]", "numberOfDependentsLessThan": 1 }, "from": {} });
    assert_eq!(found(modules, json!({ "forbidden": [used] })), ["used: c.ts > c.ts []"]);
    let required = json!({ "name": "needs", "module": { "path": "^[ac]" }, "to": { "path": "^b" } });
    assert_eq!(
        found(modules, json!({ "required": [required] })),
        ["needs: c.ts > c.ts []"]
    );
}

#[test]
fn what_no_rule_allows_is_told_first_by_severity() {
    let modules: &[(&str, &[&str])] = &[("x/a.ts", &["y/b.ts", "x/c.ts"]), ("x/c.ts", &[]), ("y/b.ts", &[])];
    let rules = json!({
        "allowed": [{ "from": { "path": "^([^/]+)/" }, "to": { "path": "^$1/" } }],
        "allowedSeverity": "info",
        "forbidden": [{ "name": "z", "severity": "error", "from": {}, "to": { "path": "c" } }],
    });
    assert_eq!(
        found(modules, rules.clone()),
        ["z: x/a.ts > x/c.ts []", "not-in-allowed: x/a.ts > y/b.ts []"]
    );
    let mut excluding = rules;
    excluding["options"] = json!({ "exclude": "^y/" });
    assert_eq!(found(modules, excluding), ["z: x/a.ts > x/c.ts []"]);
}
