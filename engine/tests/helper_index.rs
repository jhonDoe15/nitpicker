mod helper_index_cases;

use helper_index_cases::{Case, java, rust, typescript};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn files(folder: &Path, under: &str, extension: &str, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder.join(under)).expect("fixture folder") {
        let entry = entry.expect("entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if under.is_empty() {
            name
        } else {
            format!("{under}/{name}")
        };
        if entry.path().is_dir() {
            files(folder, &path, extension, found);
        } else if path.ends_with(extension) {
            found.push(path);
        }
    }
}

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn scratch() -> PathBuf {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("helper-index-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

fn run(project: &Path, language: &str, listed: &[String], ask: &[(&str, &str)]) -> Value {
    let temporary = scratch();
    let (list, asked, out) = (
        temporary.join("files"),
        temporary.join("ask"),
        temporary.join("out.json"),
    );
    std::fs::write(&list, listed.join("\n")).expect("file list");
    let questions: Vec<Value> = ask
        .iter()
        .map(|(from, helper)| json!({ "from": from, "helper": helper }))
        .collect();
    std::fs::write(&asked, Value::Array(questions).to_string()).expect("questions");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["helpers", "--language", language, "--project"])
        .arg(project)
        .arg("--files")
        .arg(&list)
        .arg("--ask")
        .arg(&asked)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("engine runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&temporary);
    report
}

fn index(language: &str, extension: &str) -> Value {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/helper-index")
        .join(language);
    let mut listed = Vec::new();
    files(&project, "", extension, &mut listed);
    listed.sort();
    run(&project, language, &listed, &[])
}

fn name(id: &Value) -> &str {
    id.as_str().and_then(|id| id.rsplit('#').next()).unwrap_or_default()
}

fn grouped(report: &Value) -> Vec<Vec<&str>> {
    let groups = report["groups"].as_array().expect("groups");
    let mut found: Vec<Vec<&str>> = groups
        .iter()
        .map(|group| {
            let mut members: Vec<&str> = group["members"].as_array().expect("members").iter().map(name).collect();
            members.sort_unstable();
            members
        })
        .collect();
    found.sort();
    found
}

fn answer(report: &Value, from: &str, helper: &str) -> String {
    let groups = report["groups"].as_array().expect("groups");
    let call = groups
        .iter()
        .flat_map(|group| group["calls"].as_array().expect("calls"))
        .find(|call| name(&call["from"]) == from && name(&call["helper"]) == helper)
        .unwrap_or_else(|| panic!("no call {from} -> {helper}"));
    let detail = call["import"]
        .as_str()
        .or_else(|| call["reason"].as_str())
        .unwrap_or_default();
    format!("{} {detail}", call["may"].as_str().unwrap_or_default())
        .trim_end()
        .to_string()
}

#[test]
fn typescript_groups_copies_and_says_who_may_call_them() {
    let report = index("typescript", ".ts");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    assert_eq!(
        grouped(&report),
        vec![
            vec!["half", "halve"],
            vec!["hidden", "later"],
            vec!["lowered", "trimmed"],
            vec!["posix", "slashed"]
        ]
    );
    assert_eq!(answer(&report, "half", "halve"), "no cycle");
    assert_eq!(answer(&report, "halve", "half"), "yes half from './back'");
    assert_eq!(answer(&report, "lowered", "trimmed"), "no no-dependency");
    assert_eq!(answer(&report, "trimmed", "lowered"), "no no-dependency");
    assert_eq!(answer(&report, "later", "hidden"), "yes");
    assert_eq!(answer(&report, "slashed", "posix"), "yes posix from './a'");
}

#[test]
fn java_names_the_import_and_refuses_a_private_helper() {
    let report = index("java", ".java");
    let (public, private) = ("Money.cents(BigDecimal)", "Invoice.rounded(BigDecimal)");
    assert_eq!(grouped(&report), vec![vec![private, public]]);
    assert_eq!(answer(&report, private, public), "yes static money.Money.cents");
    assert_eq!(answer(&report, public, private), "no not-exported");
}

#[test]
fn rust_follows_the_module_chain() {
    let report = index("rust", ".rs");
    assert_eq!(
        grouped(&report),
        vec![vec!["double_up", "twice"], vec!["square_up", "squared"]]
    );
    assert_eq!(answer(&report, "twice", "double_up"), "yes demo::text::double_up");
    assert_eq!(answer(&report, "squared", "square_up"), "yes demo::hidden::square_up");
    assert_eq!(answer(&report, "double_up", "twice"), "no not-visible");
}

fn spelled(report: &Value) -> Vec<String> {
    let matches = report["matches"].as_array().expect("matches");
    matches
        .iter()
        .map(|found| {
            let file = found["file"]
                .as_str()
                .unwrap_or_default()
                .rsplit('/')
                .next()
                .unwrap_or_default();
            let (line, helper) = (&found["line"], name(&found["helper"]));
            let may = found["may"].as_str().unwrap_or_default();
            format!("{file}:{line} {helper} {may}")
        })
        .collect()
}

#[test]
fn an_expression_that_spells_a_helper_out_is_found_with_its_arguments() {
    let typescript = index("typescript", ".ts");
    assert_eq!(spelled(&typescript), vec!["inline.ts:3 posix yes"]);
    assert_eq!(typescript["matches"][0]["arguments"][0]["text"], "root");
    let java = index("java", ".java");
    assert_eq!(spelled(&java), vec!["Invoice.java:9 Money.cents(BigDecimal) yes"]);
    assert_eq!(java["matches"][0]["arguments"][0]["pure"], false);
    assert_eq!(spelled(&index("rust", ".rs")), vec!["user.rs:3 double_up yes"]);
}

fn written(language: &str, case: &Case, ask: &[(&str, &str)]) -> Value {
    let project = scratch();
    for (path, text) in &case.files {
        let file = project.join(path);
        std::fs::create_dir_all(file.parent().expect("folder")).expect("project folder");
        std::fs::write(file, text).expect("project file");
    }
    let sources = [".ts", ".rs", ".java"];
    let listed: Vec<String> = case
        .files
        .iter()
        .map(|(path, _)| path.clone())
        .filter(|path| sources.iter().any(|end| path.ends_with(end)))
        .collect();
    let report = run(&project, language, &listed, ask);
    let _ = std::fs::remove_dir_all(&project);
    report
}

fn shared(report: &Value) -> bool {
    report["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .any(|group| !group["shared"].is_null())
}

fn replaceable(report: &Value) -> usize {
    let safe = |found: &&Value| {
        let arguments = found["arguments"].as_array().expect("arguments");
        found["may"] == "yes" && arguments.iter().all(|one| one["pure"] == true && one["fits"] != false)
    };
    report["matches"]
        .as_array()
        .expect("matches")
        .iter()
        .filter(safe)
        .count()
}

fn languages() -> [(&'static str, helper_index_cases::Cases); 3] {
    [("typescript", typescript()), ("java", java()), ("rust", rust())]
}

#[test]
fn bodies_that_behave_differently_get_no_shared_helper() {
    for (language, cases) in languages() {
        for case in cases.copies {
            let report = written(language, &case, &[]);
            assert!(!shared(&report), "{language} {}: {}", case.name, report["groups"]);
        }
    }
}

#[test]
fn expressions_a_call_would_change_are_not_offered() {
    for (language, cases) in languages() {
        for case in cases.expressions {
            let report = written(language, &case, &[]);
            assert_eq!(
                replaceable(&report),
                0,
                "{language} {}: {}",
                case.name,
                report["matches"]
            );
        }
        for case in cases.spelled {
            let report = written(language, &case, &[]);
            assert_eq!(
                replaceable(&report),
                1,
                "{language} {}: {}",
                case.name,
                report["matches"]
            );
        }
    }
}

#[test]
fn calls_that_would_not_build_or_would_loop_are_not_allowed() {
    for (language, cases) in languages() {
        for (case, from, helper, expected) in cases.calls {
            let report = written(language, &case, &[(from, helper)]);
            let answer = &report["answers"][0]["answer"];
            let detail = answer["import"]
                .as_str()
                .or_else(|| answer["reason"].as_str())
                .unwrap_or_default();
            let got = format!("{} {detail}", answer["may"].as_str().unwrap_or_default());
            assert_eq!(got.trim_end(), expected, "{language} {}", case.name);
        }
    }
}
