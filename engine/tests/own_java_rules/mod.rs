use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

const MARK: &str = "// reported";

type Lines = BTreeMap<String, BTreeSet<u64>>;

fn query(rule: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/java/gradle/pmd-main-ruleset.xml");
    let ruleset = std::fs::read_to_string(file).expect("ruleset");
    let pattern = format!(r#"(?s)<rule name="{rule}".*?<!\[CDATA\[(.*?)\]\]>"#);
    regex::Regex::new(&pattern)
        .expect("pattern")
        .captures(&ruleset)
        .unwrap_or_else(|| panic!("no rule {rule}"))[1]
        .to_string()
}

fn sources(head: &str, cases: &str) -> BTreeMap<String, String> {
    cases
        .split("## ")
        .skip(1)
        .map(|case| {
            let (name, body) = case.split_once('\n').expect("a case has a body");
            (name.to_string(), format!("{head}{body}}}\n"))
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

fn found(rule: &str, group: &str, sources: &BTreeMap<String, String>) -> Lines {
    let dir = std::env::temp_dir().join(format!("nitpicker-{rule}-{group}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<&String> = sources.keys().collect();
    for (at, text) in sources.values().enumerate() {
        std::fs::create_dir_all(dir.join(format!("src/{at}"))).expect("case folder");
        std::fs::write(dir.join(format!("src/{at}/Case.java")), text).expect("case");
    }
    let rules = serde_json::json!([{ "name": rule, "file": "pmd-main-ruleset.xml", "xpath": query(rule), "message": "", "suppress": "", "properties": {} }]);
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

pub fn check(rule: &str, head: &str, group: &str, cases: &str) {
    let sources = sources(head, cases);
    let (expected, found) = (marked(&sources), found(rule, group, &sources));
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
