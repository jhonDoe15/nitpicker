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
