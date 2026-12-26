//! The SpotBugs view of the class path: classes from an entry SpotBugs cannot load are hidden from the detectors
//! that mirror it. Each case under `tests/fixtures/spotbugs-visible/<case>/` holds `src/` (the analysed sources),
//! `lib/` (class files the compile class path has, built from `lib-src/` with `javac -g -parameters -d lib`), and
//! optionally `shadow/` (built from `shadow-src/` the same way): an entry ahead of `lib` that the flag never lists.
//! The engine runs three ways: no `--spotbugs-classpath`, a flag listing `lib`, and an empty flag. SpotBugs 4.9.8
//! gave the rows in `tests/expected/spotbugs-visible.json`: "none" and "listed" with `lib` as auxiliary class path,
//! "empty" without it (`parity/spotbugs/run.sh <classes> <out.xml> [aux]`, then `rows.py --json`). `np_lib` was compiled
//! and run with `jsr305-3.0.2.jar` on javac's and SpotBugs' class path in every mode; the engine runs without it.
//! `taint_lib`'s rows came from runs with `JAVA_TOOL_OPTIONS=-Dfindsecbugs.injection.customconfigfile.SqlInjectionDetector=<languages/java/gradle/security>/jakarta-sinks.txt|SQL_INJECTION_JPA:<...>/spring-jdbc-sinks.txt|SQL_INJECTION_SPRING_JDBC`, as the Gradle init script sets it.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, String);

/// One case of the expected file: the patterns it checks (a pattern SpotBugs is silent on in every mode still
/// belongs here, so the engine must be silent on it too) and SpotBugs' rows per mode. Exactly one of `none` (SpotBugs'
/// rows) and `none_engine` (the engine's own no-flag rows) is given: `none_engine` is the explicit choice for a case where
/// the engine without the flag legitimately differs from SpotBugs, because a class path copy of a JDK class wins over
/// the JDK's.
#[derive(serde::Deserialize)]
struct Expected {
    patterns: Vec<String>,
    none: Option<Vec<Row>>,
    none_engine: Option<Vec<Row>>,
    listed: Vec<Row>,
    empty: Vec<Row>,
}

/// The engine's SpotBugs rows for the case's sources, with the case's `lib` on the compile class path.
fn run(case: &Path, flag: Option<&Path>) -> Vec<Row> {
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-visible-{}-{}.json",
        case.display().to_string().replace('/', "_"),
        std::process::id()
    ));
    let sources = case.join("src");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(&sources).args(["--rules", "_SpotBugs", "--spotbugs-exact"]);
    // `shadow/` is an earlier class path entry SpotBugs never sees: it holds names the later `lib` or the JDK also declare.
    if case.join("shadow").is_dir() {
        command.arg("--classpath").arg(case.join("shadow"));
    }
    command.arg("--classpath").arg(case.join("lib")).arg("--out").arg(&out);
    if let Some(flag) = flag {
        command.arg("--spotbugs-classpath").arg(flag);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", sources.display());
    let mut rows: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let message = finding["message"].as_str().expect("message");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                message.to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn views_report_what_spotbugs_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected: BTreeMap<String, Expected> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("spotbugs-visible.json")).expect("expected"),
    )
    .expect("rows");
    let scratch = std::env::temp_dir().join(format!("nitpicker-engine-visible-flags-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let empty = scratch.join("empty.txt");
    std::fs::write(&empty, "").expect("empty flag file");
    for (name, want) in expected {
        let case = root.join("fixtures").join("spotbugs-visible").join(&name);
        let listed = scratch.join(format!("{name}.txt"));
        std::fs::write(&listed, case.join("lib").display().to_string()).expect("flag file");
        assert!(
            want.none.is_some() != want.none_engine.is_some(),
            "case {name}: give exactly one of none and none_engine"
        );
        let no_flag = want.none.as_ref().or(want.none_engine.as_ref());
        for (mode, flag, rows) in [
            ("none", None, no_flag),
            ("listed", Some(listed.as_path()), Some(&want.listed)),
            ("empty", Some(empty.as_path()), Some(&want.empty)),
        ] {
            let rows = rows.expect("rows of the mode");
            // Only the rows of the case's patterns count; other SpotBugs patterns in the sources are noise here.
            let found: Vec<Row> = run(&case, flag)
                .into_iter()
                .filter(|row| want.patterns.contains(&row.1))
                .collect();
            let mut rows = rows.clone();
            rows.sort();
            assert_eq!(found, rows, "case {name}, mode {mode}");
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
