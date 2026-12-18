//! The findings reports of `java` and `typescript-lint` hold to `spec/engine-report.schema.json`: each run here is
//! checked against the schema with the repository's own JSON Schema validator (Ajv, run by Node).
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn engine(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(args).current_dir(ROOT).output().expect("engine runs");
    assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("utf-8")
}

fn scratch() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-report-schema-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

fn reports(folder: &Path) -> Vec<(String, String)> {
    let broken_java = folder.join("Broken.java");
    std::fs::write(&broken_java, "class Broken {\n").expect("java");
    let sources = format!("{ROOT}/tests/fixtures/custom-rules/java/src");
    let java = engine(&[&sources, broken_java.to_str().expect("path"), "--custom-rules", "tests/fixtures/custom-rules/java/rules", "--rules", "NeedBraces,SystemOut"]);
    let typescript_sources = format!("{ROOT}/tests/fixtures/custom-rules/typescript/src");
    let mut lines: Vec<String> = std::fs::read_dir(&typescript_sources)
        .expect("sources")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.is_file())
        .map(|path| format!("{}\t{}", path.display(), path.file_name().expect("name").to_string_lossy()))
        .collect();
    let broken_typescript = folder.join("broken.ts");
    std::fs::write(&broken_typescript, "let = ;\n").expect("typescript");
    lines.push(format!("{}\tbroken.ts", broken_typescript.display()));
    let list = folder.join("list.txt");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let list = list.to_str().expect("path");
    let custom = engine(&["typescript-lint", "--files", list, "--custom-rules", "tests/fixtures/custom-rules/typescript/rules"]);
    let typed = engine(&["typescript-lint", "--files", list, "--rules", "strict-boolean-expressions,no-generic-name"]);
    let rust_sources = format!("{ROOT}/tests/fixtures/rust/rules/sample.rs");
    let rust = engine(&["rust", &rust_sources, "--custom-rules", "tests/fixtures/rust/rules", "--duplicates", "100"]);
    let python_sources = format!("{ROOT}/tests/fixtures/python/rules/sample.py");
    let broken_python = folder.join("broken.py");
    std::fs::write(&broken_python, "def broken(:\n").expect("python");
    let python = engine(&[
        "python",
        &python_sources,
        broken_python.to_str().expect("path"),
        "--custom-rules",
        "tests/fixtures/python/rules",
        "--duplicates",
        "10",
    ]);
    vec![
        ("java".into(), java),
        ("typescript-lint custom".into(), custom),
        ("typescript-lint typed".into(), typed),
        ("rust".into(), rust),
        ("python".into(), python),
    ]
}

const VALIDATE: &str = r#"
const Ajv = require('ajv');
const fs = require('node:fs');
const [schema, ...files] = process.argv.slice(1);
const validate = new Ajv({ allErrors: true }).compile(JSON.parse(fs.readFileSync(schema, 'utf8')));
let failed = 0;
for (const file of files) {
  if (!validate(JSON.parse(fs.readFileSync(file, 'utf8')))) {
    failed += 1;
    console.log(file, JSON.stringify(validate.errors.slice(0, 5)));
  }
}
process.exit(failed === 0 ? 0 : 1);
"#;

#[test]
fn each_findings_report_holds_to_the_schema() {
    let folder = scratch();
    let repository = Path::new(ROOT).parent().expect("repository");
    let mut written = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (index, (name, report)) in reports(&folder).into_iter().enumerate() {
        let value: serde_json::Value = serde_json::from_str(&report).expect("json");
        for finding in value["findings"].as_array().expect("findings") {
            seen.insert(format!("{name} finding"));
            if finding.get("endLine").is_some() {
                seen.insert("end".to_string());
            }
        }
        for hand_back in value["handBacks"].as_array().expect("hand-backs") {
            seen.insert(hand_back["reason"].as_str().expect("reason").to_string());
        }
        let file = folder.join(format!("report-{index}.json"));
        std::fs::write(&file, report).expect("report");
        written.push(file);
    }
    for expected in ["java finding", "typescript-lint custom finding", "rust finding", "python finding", "end", "unparsed", "no-types"] {
        assert!(seen.contains(expected), "no {expected} to check: {seen:?}");
    }
    let output = Command::new("node")
        .current_dir(repository)
        .args(["-e", VALIDATE, "spec/engine-report.schema.json"])
        .args(&written)
        .output()
        .expect("node runs");
    assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn sarif_and_legacy_formats_write_the_same_findings() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-report-formats-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let source = folder.join("A.java");
    std::fs::write(&source, "class A {\n  void f(int a) {\n    if (a > 1) return;\n    System.out.println(a);\n  }\n}\n").expect("java");
    let source = source.to_str().expect("path");
    let report: serde_json::Value = serde_json::from_str(&engine(&[source, "--rules", "NeedBraces,SystemOut"])).expect("report");
    let sarif: serde_json::Value = serde_json::from_str(&engine(&[source, "--rules", "NeedBraces,SystemOut", "--format", "sarif"])).expect("sarif");
    let legacy: serde_json::Value = serde_json::from_str(&engine(&["--format", "legacy", source, "--rules", "NeedBraces,SystemOut"])).expect("legacy");
    let rules = |findings: &serde_json::Value, key: &str| -> Vec<String> {
        let mut rules: Vec<String> = findings.as_array().expect("list").iter().map(|finding| finding[key].as_str().expect("rule").to_string()).collect();
        rules.sort();
        rules
    };
    assert_eq!(rules(&report["findings"], "rule"), ["NeedBraces", "SystemOut"]);
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(rules(&sarif["runs"][0]["results"], "ruleId"), ["NeedBraces", "SystemOut"]);
    assert_eq!(rules(&legacy["findings"], "rule"), ["NeedBraces", "SystemOut"]);
    assert!(legacy.get("schemaVersion").is_none() && legacy["syntaxErrorFiles"].is_array());
    let location = &sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"];
    assert!(location["artifactLocation"]["uri"].as_str().is_some_and(|uri| uri.starts_with("file:///")), "{location}");
    assert!(location["region"]["startLine"].as_u64().is_some_and(|line| line >= 1));
    let _ = std::fs::remove_dir_all(&folder);
}
