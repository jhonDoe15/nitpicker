//! Immutable on the engine: each case folder of `tests/fixtures/errorprone-immutable/cases` (the cases of Error Prone's
//! own tests, the old precondition fixture and probes) against a compiled stub library of the annotations and
//! collections it names. The rows come from Error Prone 2.50.0 run on the same sources and classes
//! (`tests/expected/errorprone-immutable.json`). Rows of a file the engine hands back to Error Prone are left out, as a
//! Java run leaves them out.
mod handed;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, u64, u64, String);

/// The files the engine gives back to Error Prone: types it cannot tell, constant suppressions and javac's names for
/// anonymous and intersection types.
const HANDED: &[(&str, &str)] = &[
    ("probe-diamond-targets", "Undecided.java"),
    ("probe-g1", "A.java"),
    ("probe-h1", "A.java"),
    ("probe-i1", "A.java"),
    ("probe-k1", "A.java"),
    ("probe-p13-C00", "C00.java"),
    ("probe-p19", "C00.java"),
    ("probe-p32-C05", "C05.java"),
    ("probe-p34-C01", "C01.java"),
    ("probe-p34-C02", "C02.java"),
    ("probe-p5-C03", "C03.java"),
    ("probe-p6-C07", "C07.java"),
    ("probe-subtype-arguments", "Captured.java"),
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-immutable")
        .join(name)
}

fn unique(case: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-immutable-{}-{case}", std::process::id()))
}

fn library() -> PathBuf {
    let classes = unique("library");
    let mut sources = Vec::new();
    let mut pending = vec![fixture("library")];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                sources.push(path);
            }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let compiled = Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .args(&sources)
        .env_remove("JAVA_TOOL_OPTIONS")
        .status();
    assert!(compiled.expect("javac runs").success());
    classes
}

/// The engine's rows for the check, and the files it hands back, on one case folder.
fn run(case: &str, classes: &Path) -> (Vec<Row>, Vec<String>) {
    let dir = fixture("cases").join(case);
    let out = unique(case).with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args([
            "--rules",
            "_ErrorProne",
            "--errorprone-only",
            "Immutable",
            "--classpath",
        ])
        .arg(classes)
        .arg("--out")
        .arg(&out)
        .output();
    assert!(status.expect("engine runs").status.success(), "{case}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", dir.display());
    let file = |finding: &serde_json::Value| {
        finding["file"]
            .as_str()
            .expect("file")
            .trim_start_matches(&prefix)
            .to_string()
    };
    let findings = report["findings"].as_array().expect("findings");
    let mut rows: Vec<Row> = findings
        .iter()
        .filter(|finding| finding["rule"] == "Immutable")
        .map(|finding| {
            let message = finding["message"].as_str().expect("message");
            let message = message.strip_prefix("[Immutable] ").unwrap_or(message).to_string();
            (
                file(finding),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                message,
            )
        })
        .collect();
    rows.sort();
    let handed: BTreeSet<String> = handed::handed_back(&report, &prefix)
        .into_iter()
        .map(|(file, _)| file)
        .collect();
    (rows, handed.into_iter().collect())
}

fn expected() -> BTreeMap<String, Vec<Row>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("errorprone-immutable.json");
    let cases: BTreeMap<String, Vec<(String, u64, u64, String)>> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("json");
    cases
}

#[test]
fn immutable_matches_error_prone_on_every_case() {
    let classes = library();
    let expected = expected();
    let mut cases: Vec<String> = std::fs::read_dir(fixture("cases"))
        .expect("cases")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    cases.sort();
    assert_eq!(cases, expected.keys().cloned().collect::<Vec<_>>());
    let chunks: Vec<Vec<String>> = cases.chunks(cases.len().div_ceil(4)).map(<[String]>::to_vec).collect();
    let results: Vec<(String, Vec<Row>, Vec<String>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = chunks
            .iter()
            .map(|chunk| {
                scope.spawn(|| {
                    chunk
                        .iter()
                        .map(|case| {
                            let (rows, handed) = run(case, &classes);
                            (case.clone(), rows, handed)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("worker"))
            .collect()
    });
    let _ = std::fs::remove_dir_all(&classes);
    for (case, rows, handed) in results {
        let wanted: Vec<String> = HANDED
            .iter()
            .filter(|(name, _)| *name == case)
            .map(|(_, file)| file.to_string())
            .collect();
        assert_eq!(handed, wanted, "{case}");
        let kept = |row: &&Row| !handed.contains(&row.0);
        let mut expected_rows: Vec<Row> = expected[&case].iter().filter(kept).cloned().collect();
        expected_rows.sort();
        assert_eq!(
            rows.iter().filter(kept).cloned().collect::<Vec<_>>(),
            expected_rows,
            "{case}"
        );
    }
}
