//! The vouched set of the PMD XPath runner: `src/java/pmd/xpath/vouched.txt` is what the parity-tested rules use,
//! and a rule sent with `vouch: true` that uses anything else is handed back to PMD instead of answered.
//! Parity compares (file, rule, line, column) only; message text is not compared.
mod handed;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn scratch(name: &str) -> PathBuf {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("nitpicker-vouched-{}-{run}-{name}", std::process::id()))
}

/// The report of the engine on a fixture with a rule list, and the facts it recorded for `--debug xpath-vouched-out`.
fn run(case: &str, rules: &Path) -> (serde_json::Value, String) {
    let (out, recorded) = (scratch("out.json"), scratch("recorded.txt"));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root().join("tests/fixtures").join(case))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(rules)
        .arg("--debug")
        .arg(format!("xpath-vouched-out={}", recorded.display()))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let facts = std::fs::read_to_string(&recorded).expect("recorded facts");
    let _ = (std::fs::remove_file(&out), std::fs::remove_file(&recorded));
    (report, facts)
}

fn listed(name: &str) -> PathBuf {
    root().join("tests/rules").join(format!("{name}.json"))
}

fn rows(report: &serde_json::Value) -> Vec<(String, String, u64, u64, String)> {
    let mut rows: Vec<_> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|f| {
            let file = f["file"].as_str().expect("file");
            (
                file.rsplit('/').next().expect("name").to_string(),
                f["rule"].as_str().expect("rule").to_string(),
                f["line"].as_u64().expect("line"),
                f["column"].as_u64().expect("column"),
                f["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

/// Facts in the order of `vouched.txt`: functions, element names, attribute pairs, images; each sorted.
fn ordered(facts: BTreeSet<String>) -> String {
    let rank = |line: &String| {
        ["fn ", "node ", "attr ", "image "]
            .iter()
            .position(|kind| line.starts_with(kind))
            .expect("a known kind")
    };
    let mut lines: Vec<String> = facts.into_iter().collect();
    lines.sort_by_key(|line| (rank(line), line.clone()));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// The (fixture, rule list) pairs `tests/parity.rs` checks against PMD with `same_as_pmd`.
fn parity_cases() -> BTreeSet<(String, String)> {
    let source = std::fs::read_to_string(root().join("tests/parity.rs")).expect("parity.rs");
    let call = regex::Regex::new(r#"same_as_pmd\("([^"]+)", "([^"]+)"\)"#).expect("pattern");
    call.captures_iter(&source)
        .map(|found| (found[1].to_string(), found[2].to_string()))
        .collect()
}

#[test]
fn the_recorded_set_is_what_the_parity_cases_use() {
    let mut facts = BTreeSet::new();
    for (case, rules) in parity_cases() {
        facts.extend(run(&case, &listed(&rules)).1.lines().map(str::to_string));
    }
    let current = ordered(facts);
    let file = root().join("src/java/pmd/xpath/vouched.txt");
    if std::env::var("NP_UPDATE_VOUCHED").is_ok() {
        std::fs::write(&file, &current).expect("write vouched.txt");
    }
    assert_eq!(
        std::fs::read_to_string(&file).expect("vouched.txt"),
        current,
        "vouched.txt is out of date: run with NP_UPDATE_VOUCHED=1"
    );
}

#[test]
fn a_vouched_rule_outside_the_set_is_handed_back_and_the_rest_answers_as_pmd() {
    let (report, _) = run("vouch", &listed("vouch-handback"));
    let rows = rows(&report);
    let expected: Vec<(String, u64, u64)> =
        serde_json::from_str(&std::fs::read_to_string(root().join("tests/expected/vouch.json")).expect("expected"))
            .map(|rows: Vec<(String, String, u64, u64)>| {
                rows.into_iter()
                    .filter(|row| row.1 == "NoPrintln")
                    .map(|(file, _, line, column)| (file, line, column))
                    .collect()
            })
            .expect("rows");
    let answered: Vec<(String, u64, u64)> = rows
        .iter()
        .filter(|row| row.1 == "NoPrintln")
        .map(|row| (row.0.clone(), row.2, row.3))
        .collect();
    assert_eq!(answered, expected);
    let handed: Vec<String> = handed::handed_back(&report, "")
        .into_iter()
        .map(|(_, rule)| rule)
        .collect();
    let mut wanted = vec![
        "FullyQualified",
        "LambdaParameter",
        "TypeInferred",
        "ResourceDeclaration",
        "FinalField",
        "AnyAttribute",
        "FileName",
        "Metric",
        "Unreadable",
        "UnreadableSuppress",
        "UnreadablePattern",
        "CatchImage",
        "RegexNameChars",
        "RegexBlockName",
        "RegexSubtraction",
    ];
    wanted.sort_unstable();
    let mut handed = handed;
    handed.sort();
    assert_eq!(handed, wanted);
    let others: BTreeSet<&str> = rows.iter().map(|row| row.1.as_str()).collect();
    assert_eq!(others, BTreeSet::from(["NoPrintln", "Unvouched"]));
    assert_eq!(
        rows.iter()
            .filter(|row| row.1 == "Unvouched")
            .map(|row| (row.2, row.3))
            .collect::<Vec<_>>(),
        vec![(7, 23)]
    );
}

#[test]
fn every_vouched_function_is_known_to_the_evaluator() {
    let vouched = std::fs::read_to_string(root().join("src/java/pmd/xpath/vouched.txt")).expect("vouched.txt");
    let rules: Vec<serde_json::Value> = vouched
        .lines()
        .filter_map(|line| line.strip_prefix("fn "))
        .enumerate()
        .map(|(at, function)| {
            let (name, arity) = function.rsplit_once('/').expect("name/arity");
            let arguments = vec!["()"; arity.parse().expect("arity")].join(", ");
            serde_json::json!({"name": format!("Fn{at}"), "file": "test", "message": function, "xpath": format!("{name}({arguments})"), "suppress": "", "properties": {}})
        })
        .collect();
    assert!(!rules.is_empty());
    let list = scratch("functions.json");
    std::fs::write(&list, serde_json::to_string(&rules).expect("json")).expect("write rules");
    let (report, _) = run("vouch", &list);
    let _ = std::fs::remove_file(&list);
    let unknown: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter_map(|f| f["message"].as_str())
        .filter(|message| message.contains("is not known"))
        .map(str::to_string)
        .collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}
