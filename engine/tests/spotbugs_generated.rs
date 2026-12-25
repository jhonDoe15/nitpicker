//! SpotBugs analyzes only a module's hand-written classes and puts generated ones on the aux class path. The engine
//! reads `--spotbugs-context-roots` the same way: files there are parsed and indexed but neither checked nor counted.
//! `expected/spotbugs-generated.json` holds what SpotBugs 4.9.8 with FindSecBugs 1.14.0 reported on the hand-written
//! classes of `spotbugs-generated` and `spotbugs-generated-lombok` (Lombok 1.18.38) and
//! `expected/spotbugs-generated-all.json` what it reports with `analyzeGenerated` on.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, String, u64, String);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn java_files(root: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).expect("fixture folder").filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            java_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "java") {
            out.push(path);
        }
    }
}

/// The engine's rows over every source under `roots`, with `context` set as the generated folders when given and
/// `classes` passed as the Lombok class files when given. Paths are cut to the part below `src` or `gen`.
fn rows_of(roots: &[&str], context: Option<&str>, classes: Option<&str>) -> BTreeSet<Row> {
    let mut files = Vec::new();
    for root in roots {
        java_files(&fixtures().join(root), &mut files);
    }
    files.sort();
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stem = std::env::temp_dir().join(format!(
        "nitpicker-engine-spotbugs-generated-{}-{run}",
        std::process::id()
    ));
    let (list, out) = (stem.with_extension("txt"), stem.with_extension("json"));
    std::fs::write(
        &list,
        files
            .iter()
            .map(|file| format!("{}\n", file.display()))
            .collect::<String>(),
    )
    .expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("--files")
        .arg(&list)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out);
    if let Some(classes) = classes {
        command.args(["--lombok", "--classes"]).arg(fixtures().join(classes));
    }
    if let Some(context) = context {
        command.arg("--spotbugs-context-roots").arg(fixtures().join(context));
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = (std::fs::remove_file(&out), std::fs::remove_file(&list));
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let below = file
                .rsplit_once("/src/")
                .or_else(|| file.rsplit_once("/gen/"))
                .map_or(file, |(_, below)| below);
            let below = below
                .strip_prefix(&format!("{}/", fixtures().display()))
                .and_then(|rest| rest.split_once('/'))
                .map_or(below, |(_, rest)| rest);
            (
                below.to_string(),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

fn expected(name: &str) -> Vec<Row> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected").join(name);
    serde_json::from_str(&std::fs::read_to_string(file).expect("expected")).expect("rows")
}

/// The expected rows that lie in a file of `fixture`'s hand-written sources.
fn expected_in(name: &str, fixture: &str) -> BTreeSet<Row> {
    expected(name)
        .into_iter()
        .filter(|row| fixtures().join(fixture).join("src").join(&row.0).exists())
        .collect()
}

/// The engine's rows on the patterns it implements, which every expected row is on.
fn implemented(rows: BTreeSet<Row>, wanted: &BTreeSet<Row>) -> BTreeSet<Row> {
    let names: BTreeSet<&str> = wanted.iter().map(|row| row.1.as_str()).collect();
    rows.into_iter().filter(|row| names.contains(row.1.as_str())).collect()
}

#[test]
fn generated_sources_are_context_and_the_hand_written_rows_match() {
    let wanted = expected_in("spotbugs-generated.json", "spotbugs-generated");
    assert_eq!(wanted.len(), 5);
    let found = rows_of(
        &["spotbugs-generated/src", "spotbugs-generated/gen"],
        Some("spotbugs-generated/gen"),
        None,
    );
    assert_eq!(found, wanted);
}

#[test]
fn analyzing_generated_code_reports_it_like_every_other_class() {
    let found = rows_of(&["spotbugs-generated/src", "spotbugs-generated/gen"], None, None);
    assert_eq!(found, expected("spotbugs-generated-all.json").into_iter().collect());
}

#[test]
fn generated_sources_next_to_lombok_are_context_too() {
    let wanted = expected_in("spotbugs-generated.json", "spotbugs-generated-lombok");
    assert_eq!(wanted.len(), 2);
    let found = rows_of(
        &["spotbugs-generated-lombok/src", "spotbugs-generated-lombok/gen"],
        Some("spotbugs-generated-lombok/gen"),
        Some("spotbugs-generated-lombok-classes"),
    );
    assert_eq!(implemented(found, &wanted), wanted);
}

#[test]
fn autovalue_and_mapstruct_output_is_context() {
    let wanted: BTreeSet<Row> = [
        ("shapes/Shapes.java", "SE_COMPARATOR_SHOULD_BE_SERIALIZABLE", 77),
        ("shapes/Shapes.java", "EQ_COMPARETO_USE_OBJECT_EQUALS", 171),
        ("shop/Prices.java", "SS_SHOULD_BE_STATIC", 6),
    ]
    .into_iter()
    .map(|(file, rule, line)| (file.to_string(), rule.to_string(), line, String::new()))
    .collect();
    let found = rows_of(
        &["errorprone-processors", "errorprone-processors-generated"],
        Some("errorprone-processors-generated"),
        None,
    );
    let found: BTreeSet<(String, String, u64)> = found.into_iter().map(|row| (row.0, row.1, row.2)).collect();
    let names: BTreeSet<&str> = wanted.iter().map(|row| row.1.as_str()).collect();
    let found: BTreeSet<(String, String, u64)> =
        found.into_iter().filter(|row| names.contains(row.1.as_str())).collect();
    assert_eq!(found, wanted.into_iter().map(|row| (row.0, row.1, row.2)).collect());
}

/// The `_Rewritten` rows (file below the fixture, line, message) of `rule` over `fixture`, with `context` generated
/// folders and `classes` as the audited class files, through the flags that start with `prefix`.
fn rewritten_of(
    rule: &str,
    prefix: &str,
    fixture: &str,
    context: Option<&str>,
    classes: &str,
) -> Vec<(String, u64, String)> {
    let source = fixtures().join(fixture);
    let mut files = Vec::new();
    java_files(&source, &mut files);
    if let Some(context) = context {
        java_files(&fixtures().join(context), &mut files);
    }
    files.sort();
    let stem = std::env::temp_dir().join(format!(
        "nitpicker-engine-{fixture}-{rule}-audit-{}",
        std::process::id()
    ));
    let (list, out) = (stem.with_extension("txt"), stem.with_extension("json"));
    std::fs::write(
        &list,
        files
            .iter()
            .map(|file| format!("{}\n", file.display()))
            .collect::<String>(),
    )
    .expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("--files")
        .arg(&list)
        .args(["--rules", rule, "--out"])
        .arg(&out);
    command.args((rule == "_SpotBugs").then_some("--spotbugs-exact"));
    command
        .arg(format!("{prefix}-audit-classes"))
        .arg(fixtures().join(classes));
    if let Some(context) = context {
        command
            .arg(format!("{prefix}-context-roots"))
            .arg(fixtures().join(context));
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = (std::fs::remove_file(&out), std::fs::remove_file(&list));
    let below = format!("{}/", source.display());
    let mut rows: Vec<(String, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_Rewritten")
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&below).unwrap_or(file).to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn classes_a_processor_changed_are_named_as_error_prone_names_them() {
    let spotbugs = rewritten_of(
        "_SpotBugs",
        "--spotbugs",
        "errorprone-processors-shapes",
        None,
        "errorprone-processors-shapes-classes",
    );
    let error_prone = rewritten_of(
        "_ErrorProne",
        "--errorprone",
        "errorprone-processors-shapes",
        None,
        "errorprone-processors-shapes-classes",
    );
    assert!(!spotbugs.is_empty());
    assert_eq!(spotbugs, error_prone);
}

#[test]
fn processors_that_only_added_files_leave_no_rewritten_class() {
    let rows = rewritten_of(
        "_SpotBugs",
        "--spotbugs",
        "errorprone-processors",
        Some("errorprone-processors-generated"),
        "errorprone-processors-classes",
    );
    assert_eq!(rows, Vec::<(String, u64, String)>::new());
}
