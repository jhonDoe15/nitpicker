//! Runs each shipped rule that names a shared concept twice over one fixture, once as its query and once as its
//! concept, and compares the rows.
use std::path::Path;
use std::process::Command;

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.split_once(start)
        .and_then(|(_, rest)| rest.split_once(end))
        .map(|(found, _)| found)
        .expect(start)
}

fn findings(rules: &[serde_json::Value], name: &str) -> Vec<serde_json::Value> {
    let list = std::env::temp_dir().join(format!("nitpicker-engine-concepts-{}-{name}.json", std::process::id()));
    std::fs::write(&list, serde_json::to_string(rules).expect("json")).expect("rule list");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("shared-concepts");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java", "--rules", "_XPath", "--format", "json", "--xpath-rules"])
        .arg(&list)
        .arg(&fixtures)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    report["findings"].as_array().expect("findings").clone()
}

#[test]
fn each_concept_reports_what_the_query_of_its_rule_reports() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/java/gradle/rulesets/pmd-main-ruleset");
    let (mut queries, mut concepts) = (Vec::new(), Vec::new());
    for name in ["HostPortColonSplit", "NewlineOnlyLineSplit"] {
        let xml = std::fs::read_to_string(folder.join(format!("{name}.xml"))).expect("rule");
        let query = serde_json::json!({
            "name": name,
            "message": "found",
            "xpath": between(&xml, "<![CDATA[", "]]>"),
        });
        let mut concept = query.clone();
        let value = between(between(&xml, "name=\"sharedConcept\"", "/>"), "value=\"", "\"");
        concept["properties"] = serde_json::json!({ "sharedConcept": { "type": "String", "value": value } });
        queries.push(query);
        concepts.push(concept);
    }
    let expected = findings(&queries, "query");
    assert!(expected.len() > 20, "{expected:?}");
    assert_eq!(findings(&concepts, "concept"), expected);
}
