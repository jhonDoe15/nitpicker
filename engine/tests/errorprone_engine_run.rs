//! Places where a Java run reported other Error Prone findings with the engine on than with it off.
//! `fixtures/errorprone-engine-run` holds one case per cause; `EXPECTED` and `EXPECTED_17` are the rows Error Prone
//! 2.50.0 gave there for the checks below, compiled with `-source 8` and with `--release 17`: no text block below
//! Java 15, a builder passed through a generic method stays a builder, a member class hides the one it would inherit,
//! a repeated `@MethodSource` names no provider for Error Prone, and `submit(task::run)` takes a `Runnable`.
//! Known difference (#3874): Error Prone reports the two providers of the repeated `@MethodSource` in `Sources.java`
//! as unused; the engine takes a method named by an annotation string of its class as used, so their rows are left
//! out here.
use std::path::Path;
use std::process::Command;

const CHECKS: &[&str] = &[
    "StringConcatToTextBlock",
    "UnnecessaryMethodReference",
    "UnnecessaryStaticImport",
    "UnnecessaryStringBuilder",
    "UnusedMethod",
];

const EXPECTED: &[(&str, &str, u64, u64)] = &[
    ("demo/run/Builders.java", "UnnecessaryStringBuilder", 15, 19),
    ("demo/run/Dispatch.java", "UnnecessaryStaticImport", 3, 1),
    ("demo/run/Tasks.java", "UnnecessaryMethodReference", 8, 21),
];

const EXPECTED_17: (&str, &str, u64, u64) = ("demo/run/Texts.java", "StringConcatToTextBlock", 4, 17);

fn rows(level: &[&str]) -> Vec<(String, String, u64, u64)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-engine-run");
    let name = level.join("").replace(['/', '\\', ':'], "_");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-run-{name}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne"])
        .args(level)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let mut found: Vec<(String, String, u64, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| CHECKS.contains(&finding["rule"].as_str().expect("rule")))
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).replace('\\', "/"),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .collect();
    found.sort();
    found
}

fn owned(rows: &[(&str, &str, u64, u64)]) -> Vec<(String, String, u64, u64)> {
    let mut owned: Vec<_> = rows
        .iter()
        .map(|(file, rule, line, column)| (file.to_string(), rule.to_string(), *line, *column))
        .collect();
    owned.sort();
    owned
}

#[test]
fn source_8_matches_error_prone() {
    assert_eq!(rows(&["--source", "8"]), owned(EXPECTED));
}

#[test]
fn release_17_adds_only_the_text_block() {
    let mut expected = EXPECTED.to_vec();
    expected.push(EXPECTED_17);
    assert_eq!(rows(&["--release", "17"]), owned(&expected));
}

#[test]
fn a_pom_xml_on_the_class_path_is_left_out_as_javac_does() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-run-pom-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let pom = folder.join("pom.xml");
    std::fs::write(&pom, "<project><packaging>pom</packaging></project>\n").expect("pom.xml");
    let found = rows(&["--source", "8", "--classpath", pom.to_str().expect("path")]);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(found, owned(EXPECTED));
}
