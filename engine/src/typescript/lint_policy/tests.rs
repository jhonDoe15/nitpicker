use super::json::Json;
use super::rules::rules_for;
use super::template::Values;
use super::{Entry, Scope, dialect, exceptions};
use rustc_hash::FxHashSet;
use std::path::Path;

fn json(text: &str) -> Json {
    serde_json::from_str(text).expect("the case is JSON")
}

fn values(text: &str) -> Values {
    let Json::Object(fields) = json(text) else {
        panic!("values are an object");
    };
    let mut values = Values::default();
    values.add(&fields);
    values
}

fn filled(value: &str, project: &str) -> String {
    let filled = values(project)
        .filled(&json(value))
        .expect("the project has the values");
    serde_json::to_string(&filled).expect("the value is JSON")
}

#[test]
fn a_name_stands_for_a_value_of_the_project() {
    let project = r#"{"runner":"jest","files":["a.ts","b.ts"],"none":null}"#;
    assert_eq!(
        filled(r#"["error",{"runner":"$runner"}]"#, project),
        r#"["error",{"runner":"jest"}]"#
    );
    assert_eq!(filled(r#"["...$files","c.ts"]"#, project), r#"["a.ts","b.ts","c.ts"]"#);
    assert_eq!(
        filled(r#"{"kept":1.50,"left out":"$none"}"#, project),
        r#"{"kept":1.50}"#
    );
}

#[test]
fn a_choice_takes_the_branch_whose_condition_holds() {
    let project = r#"{"react":true,"native":false,"files":["a.ts"],"empty":[],"version":"19.0.0","none":null}"#;
    let choice = |condition: &str| format!(r#"[{{"$when":"{condition}","$is":"yes","$else":"no"}}]"#);
    for (condition, expected) in [
        ("react", "yes"),
        ("react & native", "no"),
        ("react & !native", "yes"),
        ("native | react", "yes"),
        ("files", "yes"),
        ("empty", "no"),
        ("version", "yes"),
        ("none", "no"),
    ] {
        assert_eq!(
            filled(&choice(condition), project),
            format!(r#"["{expected}"]"#),
            "{condition}"
        );
    }
    assert_eq!(filled(r#"["a",{"$when":"native","$is":"b"}]"#, project), r#"["a"]"#);
    assert_eq!(
        filled(r#"[{"$when":"react","$is":"...$files"}]"#, project),
        r#"["a.ts"]"#
    );
}

#[test]
fn globs_go_below_each_source_root() {
    let project = r#"{"sourceRoots":["src","."]}"#;
    let expected = r#"["src/*.ts","src/a/*.ts","*.ts","a/*.ts"]"#;
    assert_eq!(filled(r#"[{"$eachSourceRoot":["*.ts","a/*.ts"]}]"#, project), expected);
}

#[test]
fn a_text_can_have_parts_that_the_project_decides() {
    let text = r#"[{"$text":["Read it with ",{"$when":"zod","$is":"Zod","$else":"$library"},"."]}]"#;
    assert_eq!(filled(text, r#"{"zod":true}"#), r#"["Read it with Zod."]"#);
    assert_eq!(
        filled(text, r#"{"zod":false,"library":"Valibot"}"#),
        r#"["Read it with Valibot."]"#
    );
}

#[test]
fn a_rule_names_the_assertions_of_the_projects_test_runner() {
    let advice = |runner: Option<&str>| {
        let rules = rules_for(runner).expect("the rules are JSON");
        let found = rules
            .0
            .iter()
            .find(|(rule, _)| rule == "testing-library/no-debugging-utils");
        found.expect("the rule is known").1.get().to_string()
    };
    assert!(advice(None).contains("toBeVisible()"));
    assert_eq!(advice(Some("jest")), advice(None));
    assert!(advice(Some("node")).contains("assert.ok(") && !advice(Some("node")).contains("chai-dom"));
    assert!(advice(Some("mocha")).contains("chai-dom"));
}

#[test]
fn a_value_nobody_gave_is_an_error() {
    let problem = values("{}")
        .filled(&json(r#""$runner""#))
        .expect_err("there is no runner");
    assert!(problem.contains("no value runner"), "{problem}");
}

fn entry(files: &str, rules: &str) -> Entry {
    let (Json::List(files), Json::Object(rules)) = (json(files), json(rules)) else {
        panic!("files are a list and rules an object");
    };
    Entry {
        scope: Scope {
            files: Some(files),
            ..Scope::default()
        },
        rules,
        ..Entry::default()
    }
}

fn shown(entries: &[Entry]) -> Vec<String> {
    let shown = |entry: &Entry| serde_json::to_string(&(&entry.scope.files, &entry.rules)).expect("an entry is JSON");
    entries.iter().map(shown).collect()
}

#[test]
fn plain_javascript_gets_an_entry_of_its_own_where_its_rules_differ() {
    let same = entry(r#"["src/**"]"#, r#"{"eqeqeq":"error"}"#);
    assert_eq!(shown(&dialect::entries(same)), [r#"[["src/**"],{"eqeqeq":"error"}]"#]);
    let rules = concat!(
        r#"{"no-restricted-syntax":["error",{"selector":"TSAsExpression"},"WithStatement"],"#,
        r#""nitpicker/no-comments":"error"}"#
    );
    let other = entry(r#"["src/**",["a","b"]]"#, rules);
    let typescript = r#"[["src/**","**/*.{ts,mts,cts}"],["a","b","**/*.{ts,mts,cts}"]]"#;
    let javascript = typescript.replace("{ts,mts,cts}", "{js,mjs,cjs,jsx}");
    let changed = concat!(
        r#"{"no-restricted-syntax":["error","WithStatement"],"#,
        r#""nitpicker/no-comments":["error",{"jsdocTypes":true}]}"#
    );
    assert_eq!(
        shown(&dialect::entries(other)),
        [format!("[{typescript},{rules}]"), format!("[{javascript},{changed}]")]
    );
}

fn lifted(rule: &str, is_all_known: bool) -> Result<Vec<String>, String> {
    let entries = [entry("[]", r#"{"vitest/expect-expect":"error","eqeqeq":"error"}"#)];
    let known: FxHashSet<&str> = ["vitest/expect-expect", "vitest/no-focused-tests", "react-x/purity"]
        .into_iter()
        .collect();
    let mut scopes = exceptions::Scopes::default();
    scopes.leave_out([&"react-x/purity".to_string()].into_iter());
    let exception = serde_json::from_value(serde_json::json!({ "rule": rule, "paths": ["a.ts"] }));
    let exceptions = vec![exception.expect("an exception")];
    scopes
        .lifted(exceptions, &entries, is_all_known.then_some(&known))
        .map(|entries| shown(&entries))
}

#[test]
fn an_exception_turns_a_known_rule_off_for_its_paths() {
    assert_eq!(
        lifted("eqeqeq", true),
        Ok(vec![r#"[["a.ts"],{"eqeqeq":"off"}]"#.to_string()])
    );
    let of_a_plugin = r#"[["a.ts"],{"vitest/no-focused-tests":"off"}]"#.to_string();
    assert_eq!(lifted("vitest/no-focused-tests", true), Ok(vec![of_a_plugin]));
    assert_eq!(
        lifted("react-x/purity", true),
        Ok(Vec::new()),
        "a rule for React projects"
    );
    let problem = lifted("eqeqeqeq", true).expect_err("no such rule");
    assert!(problem.contains("name unknown rules: eqeqeqeq."), "{problem}");
}

#[test]
fn an_exception_can_be_for_a_rule_that_the_projects_own_config_adds() {
    let of_the_project = r#"[["a.ts"],{"no-alert":"off"}]"#.to_string();
    assert_eq!(lifted("no-alert", false), Ok(vec![of_the_project]));
    assert_eq!(
        lifted("react-x/purity", false),
        Ok(Vec::new()),
        "a rule for React projects"
    );
}

#[test]
fn a_project_without_a_policy_file_gets_the_entries_of_its_test_runner() {
    let asked = r#"{"policy":null,"exceptions":[],"emitsDecoratorMetadata":false,"values":{
        "runner":"vitest","reactVersion":null,"manualCleanup":false,"styling":null,"validationLibrary":"zod",
        "untypedJavascript":true,
        "checkedJavascript":[],"carried":[],"yamlMajor":null,"nodeFetchTimeout":true,"httpDefaults":[],
        "setupFiles":[],"setupFilesBesideTests":[],"stubRestores":[],"restoringTests":[],"clearingTests":[],
        "testEnvironments":[],"domProduction":[],"runnerTestPaths":[]}}"#;
    let config = super::entries(Path::new("/nowhere"), asked).expect("the policy fits every project");
    assert!(config.contains(r#""vitest/expect-expect":["error""#));
    assert!(!config.contains("jest/expect-expect"));
    assert!(
        !config.contains(r#""$"#) && !config.contains("...$"),
        "every name of the policy is filled in"
    );
    let unknown = super::entries(Path::new("/nowhere"), &asked.replace("vitest", "ava"));
    assert_eq!(unknown.err().as_deref(), Some("Unknown test runner: ava"));
}

#[test]
fn the_coding_standards_follow_the_layout_and_only_their_own_exceptions() {
    let asked = r#"{"codingStandards":true,"exceptions":[
        {"rule":"nitpicker/preserve-error-cause","paths":["src/old.ts"]},{"rule":"eqeqeq","paths":["src/a.ts"]}]}"#;
    let entries = super::entries(Path::new("/nowhere"), asked).expect("they fit every project");
    let found: Vec<serde_json::Value> = serde_json::from_str(&entries).expect("JSON");
    let last = found.last().expect("an entry");
    assert_eq!(last["scope"]["files"], serde_json::json!(["src/old.ts"]));
    assert_eq!(
        last["rules"],
        serde_json::json!({"nitpicker/preserve-error-cause":"off"})
    );
    assert_eq!(found.len(), 6, "{entries}");
    assert!(!entries.contains("...$") && !entries.contains("eqeqeq"));
}
