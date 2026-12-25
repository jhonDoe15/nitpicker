use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

const RULE: &str = "LinearLookupInLoop";
const MARK: &str = "// reported";
const HEAD: &str = "package shop;

import java.util.*;
import java.util.stream.*;

class Case {
    record User(String id, String team, String name) {}

    record Order(String id, String userId, String team, int total) {}

    static void use(Object value) {}

    static void show(User user, Object value) {}

    static void refresh(Object value) {}

";

type Lines = BTreeMap<String, BTreeSet<u64>>;

fn query() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/java/gradle/pmd-main-ruleset.xml");
    let ruleset = std::fs::read_to_string(file).expect("ruleset");
    let pattern = format!(r#"(?s)<rule name="{RULE}".*?<!\[CDATA\[(.*?)\]\]>"#);
    regex::Regex::new(&pattern)
        .expect("pattern")
        .captures(&ruleset)
        .expect("rule")[1]
        .to_string()
}

fn sources(cases: &str) -> BTreeMap<String, String> {
    cases
        .split("## ")
        .skip(1)
        .map(|case| {
            let (name, body) = case.split_once('\n').expect("a case has a body");
            (name.to_string(), format!("{HEAD}{body}}}\n"))
        })
        .collect()
}

fn marked(sources: &BTreeMap<String, String>) -> Lines {
    let lines = |text: &str| {
        (1..)
            .zip(text.lines())
            .filter(|(_, line)| line.ends_with(MARK))
            .map(|(at, _)| at)
            .collect()
    };
    sources.iter().map(|(name, text)| (name.clone(), lines(text))).collect()
}

fn found(group: &str, sources: &BTreeMap<String, String>) -> Lines {
    let dir = std::env::temp_dir().join(format!("nitpicker-linear-lookup-{group}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<&String> = sources.keys().collect();
    for (at, text) in sources.values().enumerate() {
        std::fs::create_dir_all(dir.join(format!("src/{at}"))).expect("case folder");
        std::fs::write(dir.join(format!("src/{at}/Case.java")), text).expect("case");
    }
    let rules = serde_json::json!([{ "name": RULE, "file": "pmd-main-ruleset.xml", "xpath": query(), "message": "", "suppress": "", "properties": {} }]);
    std::fs::write(dir.join("rules.json"), rules.to_string()).expect("rules");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(dir.join("src"))
        .args(["--rules", "_XPath", "--out"])
        .arg(dir.join("out.json"))
        .arg("--xpath-rules")
        .arg(dir.join("rules.json"))
        .output()
        .expect("run nitpicker-engine");
    assert!(
        output.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("out.json")).expect("report")).expect("json");
    let mut lines: Lines = names.iter().map(|name| ((*name).clone(), BTreeSet::new())).collect();
    for finding in report["findings"].as_array().expect("findings") {
        let file = Path::new(finding["file"].as_str().expect("file"));
        let folder = file
            .parent()
            .and_then(Path::file_name)
            .expect("folder")
            .to_string_lossy();
        let name = names[folder.parse::<usize>().expect("case number")];
        lines
            .get_mut(name)
            .expect("case")
            .insert(finding["line"].as_u64().expect("line"));
    }
    let _ = std::fs::remove_dir_all(&dir);
    lines
}

fn check(group: &str, cases: &str) {
    let sources = sources(cases);
    let (expected, found) = (marked(&sources), found(group, &sources));
    let wrong: Vec<String> = expected
        .iter()
        .filter(|(name, lines)| found[*name] != **lines)
        .map(|(name, lines)| format!("{name}: expected lines {lines:?}, found {:?}", found[name]))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} cases are wrong:\n{}",
        wrong.len(),
        expected.len(),
        wrong.join("\n")
    );
}

#[test]
fn every_way_to_search_a_list_per_element_is_reported() {
    check("reported", include_str!("linear_lookup/reported.txt"));
}

#[test]
fn short_changing_and_single_searches_are_left_alone() {
    check("silent", include_str!("linear_lookup/silent.txt"));
}
