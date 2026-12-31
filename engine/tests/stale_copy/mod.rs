#![allow(dead_code)]

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const MARK: &str = "//~ ";
const FORM: &str = "import { useState } from 'react';
export function Form({ user, onSave }) {
  const [name, setName] = useState(user?.name ?? '');
  return <input value={name} onChange={(e) => setName(e.target.value)} onBlur={() => onSave(name)} />;
}
";
const LIST: &str = "import { useState } from 'react';
import { Form } from './form';
export function List({ users }) {
  const [picked, setPicked] = useState(users[0]);
  return (
    <div>
      {users.map((user) => <button key={user.id} onClick={() => setPicked(user)}>{user.name}</button>)}
      <Form user={picked} />
    </div>
  );
}
";
const PLACE: &str = "list.tsx:8";
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line What.value` that it marks as reported.
#[derive(Default)]
struct Case {
    files: Vec<(String, String)>,
    expected: Vec<String>,
}

fn names(marked: &str) -> impl Iterator<Item = &str> {
    marked.split_whitespace()
}

impl Case {
    fn has(&self, wanted: &str) -> bool {
        self.files.iter().any(|(file, _)| file == wanted)
    }

    fn add(&mut self, line: &str) {
        if let Some(file) = line.strip_prefix("--- ") {
            return self.files.push((file.to_string(), String::new()));
        }
        let (file, text) = self.files.last_mut().expect("a case starts with a file");
        let (code, marked) = line.split_once(MARK).unwrap_or((line, ""));
        text.push_str(code.trim_end());
        text.push('\n');
        let number = text.lines().count();
        self.expected
            .extend(names(marked).map(|name| format!("{file}:{number} {name}")));
    }
}

fn title(line: &str) -> Option<(&str, &str)> {
    let title = line.strip_prefix("=== ")?;
    Some(
        title
            .split_once(MARK)
            .map_or((title, ""), |(name, marked)| (name.trim_end(), marked)),
    )
}

/// The case named `wanted` of a case file: `=== <name>` starts a case and `--- <path>` a file of it. `//~ What.value`
/// at the end of a line says that the line is reported: `What` keeps the first `value` it gets. The engine never sees
/// the mark. A case with only a `form.tsx` is used by the usual list, one with only a `list.tsx` shows the usual form,
/// and a mark after the name of the case is about the usual list.
fn read(cases: &str, wanted: &str) -> Case {
    let mut lines = cases
        .lines()
        .skip_while(|line| title(line).is_none_or(|(name, _)| name != wanted));
    let (_, marked) = lines
        .next()
        .and_then(title)
        .unwrap_or_else(|| panic!("no case `{wanted}`"));
    let mut case = Case::default();
    lines
        .take_while(|line| title(line).is_none())
        .for_each(|line| case.add(line));
    if case.has("form.tsx") && !case.has("list.tsx") {
        case.files.push(("list.tsx".to_string(), LIST.to_string()));
        case.expected
            .extend(names(marked).map(|name| format!("{PLACE} {name}")));
    } else {
        assert!(marked.is_empty(), "`{wanted}` has a list of its own to mark");
    }
    if case.has("list.tsx") && !case.has("form.tsx") {
        case.files.push(("form.tsx".to_string(), FORM.to_string()));
    }
    case
}

fn answered(files: &[(String, String)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("np-stale-copy-cases-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let listed: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    std::fs::write(root.join("files.txt"), listed.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stale-prop-copy", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    serde_json::from_str(&output).expect("json")
}

/// The findings of a case.
pub fn findings(cases: &str, name: &str) -> Vec<Value> {
    let output = answered(&read(cases, name).files);
    assert_eq!(output["handBacks"], serde_json::json!([]), "{name}");
    output["findings"].as_array().expect("findings").clone()
}

/// What keeps which value: the first two names in backticks.
fn kept(finding: &Value) -> String {
    let message = finding["message"].as_str().expect("message");
    let quoted: Vec<&str> = message.split('`').skip(1).step_by(2).take(2).collect();
    quoted.join(".")
}

/// Reports exactly the marked lines.
pub fn assert_case(cases: &str, name: &str) {
    let mut expected = read(cases, name).expected;
    let place = |found: &Value| {
        format!(
            "{}:{} {}",
            found["file"].as_str().expect("file"),
            found["line"],
            kept(found)
        )
    };
    let mut found: Vec<String> = findings(cases, name).iter().map(place).collect();
    expected.sort();
    found.sort();
    assert_eq!(found, expected, "{name}: found, then expected");
}

/// Every case of a file has a test.
pub fn assert_all_tested(cases: &str, tested: &[&str]) {
    let mut named: Vec<&str> = cases.lines().filter_map(title).map(|(name, _)| name).collect();
    let mut tested = tested.to_vec();
    named.sort_unstable();
    tested.sort_unstable();
    assert_eq!(named, tested);
}
