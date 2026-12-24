use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const MARK: &str = "// reported";
const NESTING_LIMIT: u64 = 2;

type Lines = BTreeMap<String, BTreeSet<String>>;

struct Project {
    root: PathBuf,
    names: Vec<String>,
}

impl Project {
    fn new(group: &str, cases: &BTreeMap<String, String>) -> Project {
        let root = std::env::temp_dir().join(format!(
            "nitpicker-java-complexity-{group}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for (at, text) in cases.values().enumerate() {
            let folder = root.join(format!("src/c{at}"));
            std::fs::create_dir_all(&folder).expect("case folder");
            std::fs::write(folder.join("Case.java"), text).expect("case");
        }
        Project {
            root,
            names: cases.keys().cloned().collect(),
        }
    }

    fn json(&self, file: &str) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(self.root.join(file)).expect("report"))
            .expect("json")
    }

    fn lines(&self, reported: impl Iterator<Item = (String, String)>) -> Lines {
        let mut lines: Lines = self
            .names
            .iter()
            .map(|name| (name.clone(), BTreeSet::new()))
            .collect();
        for (file, line) in reported {
            let folder = Path::new(&file)
                .parent()
                .and_then(Path::file_name)
                .expect("folder")
                .to_string_lossy()
                .into_owned();
            let name = &self.names[folder[1..].parse::<usize>().expect("case number")];
            lines.get_mut(name).expect("case").insert(line);
        }
        lines
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn cases(text: &str) -> BTreeMap<String, String> {
    text.split("## ")
        .skip(1)
        .map(|case| {
            let (name, body) = case.split_once('\n').expect("a case has a body");
            (name.to_string(), body.to_string())
        })
        .collect()
}

fn marked(cases: &BTreeMap<String, String>) -> Lines {
    let lines = |text: &str| {
        (1..)
            .zip(text.lines())
            .filter_map(|(at, line)| {
                line.split_once(MARK)
                    .map(|(_, figure)| format!("{at}{}", figure.trim_end()))
            })
            .collect()
    };
    cases
        .iter()
        .map(|(name, text)| (name.clone(), lines(text)))
        .collect()
}

fn run(command: &mut Command) {
    let output = command.output().expect("run nitpicker-engine");
    assert!(
        output.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn text(value: &serde_json::Value) -> String {
    value.as_str().expect("text").to_string()
}

fn too_deep(group: &str, cases: &BTreeMap<String, String>) -> Lines {
    let project = Project::new(group, cases);
    run(Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-structure", "--structure"])
        .arg(project.root.join("structure.json"))
        .arg("--classes")
        .arg(project.root.join("classes.json"))
        .arg("--project")
        .arg(&project.root)
        .arg("src"));
    let report = project.json("structure.json");
    let functions = report["functions"].as_array().expect("functions").iter();
    let deep = functions.filter(|entry| {
        entry["maxControlNesting"]
            .as_u64()
            .is_some_and(|depth| depth > NESTING_LIMIT)
    });
    project.lines(deep.map(|entry| {
        (
            text(&entry["file"]),
            format!("{} {}", entry["start"], entry["maxControlNesting"]),
        )
    }))
}

fn rule_part(rule: &str, pattern: &str) -> Option<String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/java/gradle/pmd-main-ruleset.xml");
    let ruleset = std::fs::read_to_string(file).expect("ruleset");
    let found = regex::Regex::new(&format!(r#"(?s)<rule name="{rule}"[^>]*?{pattern}"#))
        .expect("pattern")
        .captures(&ruleset);
    found.map(|parts| parts[1].to_string())
}

fn found(rule: &str, group: &str, cases: &BTreeMap<String, String>) -> Lines {
    let project = Project::new(group, cases);
    let Some(query) = rule_part(rule, r#">.*?<!\[CDATA\[(.*?)\]\]>"#) else {
        return project.lines(std::iter::empty());
    };
    let rules = serde_json::json!([{
        "name": rule,
        "file": "pmd-main-ruleset.xml",
        "xpath": query,
        "message": "",
        "suppress": "",
        "properties": {}
    }]);
    std::fs::write(project.root.join("rules.json"), rules.to_string()).expect("rules");
    run(Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(project.root.join("src"))
        .args(["--rules", "_XPath", "--out"])
        .arg(project.root.join("out.json"))
        .arg("--xpath-rules")
        .arg(project.root.join("rules.json")));
    let report = project.json("out.json");
    let findings = report["findings"].as_array().expect("findings").iter();
    project.lines(findings.map(|finding| (text(&finding["file"]), finding["line"].to_string())))
}

fn check(expected: &Lines, found: &Lines) {
    let wrong: Vec<String> = expected
        .iter()
        .filter(|(name, lines)| found[*name] != **lines)
        .map(|(name, lines)| format!("{name}: expected {lines:?}, found {:?}", found[name]))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} cases are wrong:\n{}",
        wrong.len(),
        expected.len(),
        wrong.join("\n")
    );
}

fn check_rule(rule: &str, group: &str, text: &str) {
    let cases = cases(text);
    check(&marked(&cases), &found(rule, group, &cases));
}

fn check_message(rule: &str, expected: &[&str]) {
    let message = rule_part(rule, r#"message="([^"]*)""#).unwrap_or_default();
    assert_eq!(message.replace("&amp;", "&"), expected.join(" "));
}

#[test]
fn list_callbacks_count_as_a_level() {
    let cases = cases(include_str!("java_complexity/nested-callbacks.txt"));
    check(&marked(&cases), &too_deep("nested", &cases));
}

#[test]
fn other_callbacks_start_again() {
    let cases = cases(include_str!("java_complexity/flat-callbacks.txt"));
    check(&marked(&cases), &too_deep("flat", &cases));
}

#[test]
fn an_else_after_a_branch_that_leaves_is_reported() {
    check_rule(
        "ElseAfterJump",
        "else-reported",
        include_str!("java_complexity/else-after-jump.txt"),
    );
}

#[test]
fn an_else_that_is_needed_is_left_alone() {
    check_rule(
        "ElseAfterJump",
        "else-silent",
        include_str!("java_complexity/else-that-stays.txt"),
    );
}

#[test]
fn the_else_message_says_what_to_do() {
    check_message(
        "ElseAfterJump",
        &[
            "This else follows a branch that always leaves.",
            "Remove the else and put its code after the if, one level less deep.",
        ],
    );
}

#[test]
fn a_ternary_in_a_ternary_is_reported_once() {
    check_rule(
        "NestedTernary",
        "ternary-reported",
        include_str!("java_complexity/nested-ternary.txt"),
    );
}

#[test]
fn separate_ternaries_are_left_alone() {
    check_rule(
        "NestedTernary",
        "ternary-silent",
        include_str!("java_complexity/single-ternary.txt"),
    );
}

#[test]
fn the_ternary_message_says_what_to_do() {
    check_message(
        "NestedTernary",
        &[
            "Do not nest ternaries.",
            "Use early returns, a switch expression, or one variable per branch.",
        ],
    );
}

#[test]
fn a_long_condition_with_both_operators_is_reported() {
    check_rule(
        "MixedCondition",
        "mixed-reported",
        include_str!("java_complexity/mixed-condition.txt"),
    );
}

#[test]
fn conditions_that_read_as_a_list_are_left_alone() {
    check_rule(
        "MixedCondition",
        "mixed-silent",
        include_str!("java_complexity/plain-condition.txt"),
    );
}

#[test]
fn the_condition_message_says_what_to_do() {
    check_message(
        "MixedCondition",
        &[
            "This condition joins five or more checks with both && and ||,",
            "so a reader has to work out which belong together.",
            "Give each group a name: a boolean variable or a small method.",
        ],
    );
}
