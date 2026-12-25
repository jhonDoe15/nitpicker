//! Rows where the engine differed from Error Prone 2.50.0 on large open-source code bases, each cut down to a
//! case folder under `fixtures/errorprone-real-rows`: `lib` is compiled with javac onto the class path, `src` is
//! checked with the case's checks and engine options. `expected.txt` holds what Error Prone reports on `src`, once
//! per place: case, file, line, column and the first line of the message.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const CASES: &[(&str, &str, &[&str])] = &[
    ("names-used-as-qualifiers", "DifferentNameButSame", &[]),
    ("names-used-as-qualifiers-2", "DifferentNameButSame", &[]),
    ("self-override-references", "UnnecessaryMethodReference", &[]),
    ("final-class-protected-members", "ProtectedMembersInFinalClass", &[]),
    ("null-collection-comments", "ReturnsNullCollection", &[]),
    ("overloads-overriding", "InconsistentOverloads", &[]),
    ("immutable-enums", "ImmutableEnumChecker", &[]),
    (
        "type-variable-statics",
        "StaticQualifiedUsingExpression,ReturnValueIgnored,BooleanLiteral",
        &[],
    ),
    ("raw-casts-in-conditionals", "PatternMatchingInstanceof", &[]),
    ("splitter-last-argument", "StringSplitter", &[]),
    ("method-reference-receivers", "NullAway", &["--nullaway-packages", "na"]),
    ("array-casts", "PatternMatchingInstanceof,BooleanLiteral", &[]),
    ("boolean-type-arguments", "BooleanLiteral", &[]),
    ("static-inner-classes", "ClassCanBeStatic", &[]),
    ("static-inner-classes-java-11", "ClassCanBeStatic", &["--release", "11"]),
    ("lambda-result-joins", "BadInstanceof", &[]),
    ("lambda-collection-uses", "ModifiedButNotUsed", &[]),
    ("anonymous-class-locks", "SynchronizeOnNonFinalField", &[]),
    ("diamond-anonymous-overloads", "InconsistentOverloads", &[]),
    ("float-ties", "FloatingPointLiteralPrecision", &[]),
    ("float-random", "FloatingPointLiteralPrecision", &[]),
    ("wildcard-receivers", "UnnecessaryMethodReference", &[]),
    ("qualified-anonymous", "NonCanonicalType", &[]),
    ("qualified-anonymous-unnamed", "NonCanonicalType", &[]),
    ("qualified-anonymous-library", "NonCanonicalType,ClassCanBeStatic", &[]),
    ("builder-casts", "UnnecessaryStringBuilder", &[]),
    ("switch-expression-var", "MissingCasesInEnumSwitch,MissingDefault", &[]),
    ("object-method-references", "CheckReturnValue", &[]),
    ("read-results", "ModifiedButNotUsed", &[]),
    ("map-keys", "NullAway", &["--nullaway-packages", "p"]),
    ("loop-iterables", "NullAway", &["--nullaway-packages", "p"]),
    ("spy-resources", "MockitoDoSetup", &[]),
    ("raw-casts-with-targets", "PatternMatchingInstanceof", &[]),
    ("raw-casts-with-targets-2", "PatternMatchingInstanceof", &[]),
    ("captured-wildcard-variables", "UnnecessaryMethodReference", &[]),
    ("type-variable-bounds", "StaticQualifiedUsingExpression", &[]),
    ("implicit-super-throws", "CheckedExceptionNotThrown", &[]),
    ("implicit-super-throws-2", "CheckedExceptionNotThrown", &[]),
    ("qualified-anonymous-shapes", "NonCanonicalType", &[]),
    ("qualified-anonymous-protected", "NonCanonicalType", &[]),
    ("qualified-anonymous-unnamed-2", "NonCanonicalType", &[]),
    ("qualified-anonymous-unnamed-3", "NonCanonicalType", &[]),
    ("qualified-anonymous-receivers", "NonCanonicalType", &[]),
    ("qualified-anonymous-generic", "NonCanonicalType", &[]),
    ("inferred-boolean-arguments", "BooleanLiteral", &[]),
    ("inferred-boolean-arguments-2", "BooleanLiteral", &[]),
    (
        "switch-expression-var-2",
        "MissingCasesInEnumSwitch,MissingDefault",
        &[],
    ),
    ("parenthesized-reads", "ModifiedButNotUsed", &[]),
    ("map-key-shapes", "NullAway", &["--nullaway-packages", "p"]),
    ("map-key-shapes-2", "NullAway", &["--nullaway-packages", "p"]),
    ("map-key-shapes-3", "NullAway", &["--nullaway-packages", "p"]),
    ("map-key-shapes-4", "NullAway", &["--nullaway-packages", "p"]),
    ("map-key-shapes-5", "NullAway", &["--nullaway-packages", "p"]),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-real-rows")
}

fn library(case: &str) -> Vec<PathBuf> {
    let folder = root().join(case).join("lib");
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|listed| listed.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    found.retain(|file| file.extension().is_some_and(|extension| extension == "java"));
    found.sort();
    found
}

fn engine_rows(case: &str, checks: &str, options: &[&str]) -> BTreeSet<String> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-real-rows-{}-{case}", std::process::id()));
    let classes = dir.join("classes");
    std::fs::create_dir_all(&classes).expect("folder");
    let sources = library(case);
    if !sources.is_empty() {
        let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
            .join("bin")
            .join("javac");
        let compiled = Command::new(javac)
            .arg("-g")
            .arg("-d")
            .arg(&classes)
            .args(&sources)
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs");
        assert!(compiled.success(), "{case}: the library compiles");
    }
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(root().join(case).join("src"))
        .args(["--rules", "_ErrorProne", "--errorprone-only", checks, "--classpath"])
        .arg(&classes);
    assert!(
        command
            .args(options)
            .arg("--out")
            .arg(&out)
            .status()
            .expect("engine runs")
            .success()
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let wanted: Vec<&str> = checks.split(',').collect();
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| wanted.contains(&rule)))
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_string();
            let message = finding["message"]
                .as_str()
                .expect("message")
                .lines()
                .next()
                .unwrap_or_default()
                .to_string();
            format!(
                "{case}|{file}|{}|{}|{message}",
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column")
            )
        })
        .collect()
}

#[test]
fn each_case_reports_what_error_prone_reports() {
    let expected = std::fs::read_to_string(root().join("expected.txt")).expect("expected rows");
    for (case, checks, options) in CASES {
        let wanted: BTreeSet<String> = expected
            .lines()
            .filter(|line| line.starts_with(&format!("{case}|")))
            .map(str::to_string)
            .collect();
        assert_eq!(engine_rows(case, checks, options), wanted, "{case}");
    }
}
