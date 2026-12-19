//! Java custom rules run in the Java pass on PMD's tree: `tests/fixtures/custom-rules/java/rules` against
//! `src/`, with the rows listed in `expected.txt`; a rule written with `xpath:` gives the rows of the built-in
//! XPath rule it copies.
use std::process::{Command, Output};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/custom-rules/java");

fn engine(args: &[&str], xpath_rules: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(args).current_dir(ROOT).env_remove("NP_XPATH_RULES");
    if let Some(path) = xpath_rules {
        command.arg("--xpath-rules").arg(path);
    }
    command.output().expect("engine")
}

fn rows(output: &Output) -> Vec<String> {
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let findings = report["findings"].as_array().expect("findings");
    findings.iter().map(|found| format!("{}:{}:{} {} {}", found["file"].as_str().unwrap_or_default(), found["line"], found["column"], found["rule"].as_str().unwrap_or_default(), found["message"].as_str().unwrap_or_default())).collect()
}

fn ids() -> String {
    let mut names: Vec<String> = std::fs::read_dir(format!("{ROOT}/rules")).expect("rules").map(|entry| format!("custom/{}", entry.expect("entry").file_name().to_string_lossy().replace(".yaml", ""))).collect();
    names.sort();
    names.join(",")
}

#[test]
fn java_rules_report_what_their_matchers_match() {
    let mut found = rows(&engine(&["src", "--custom-rules", "rules", "--rules", &ids()], None));
    found.sort();
    let expected = std::fs::read_to_string(format!("{ROOT}/expected.txt")).expect("expected");
    assert_eq!(found.iter().map(|row| format!("{row}\n")).collect::<String>(), expected);
}

#[test]
fn rules_named_alone_run_alone() {
    let found = rows(&engine(&["src", "--custom-rules", "rules", "--rules", "custom/kind-synchronized"], None));
    assert_eq!(found, vec!["src/app/Orders.java:53:9 custom/kind-synchronized a synchronized block".to_string()]);
}

#[test]
fn an_xpath_rule_gives_the_rows_of_the_built_in_rule() {
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("rules/all.json")).expect("rules");
    for (built_in, custom) in [("DoNotThrowExceptionInFinally", "throw-in-finally"), ("UseProperClassLoader", "class-loader")] {
        let rule = all.iter().find(|rule| rule["name"] == built_in).expect("built-in rule");
        let list = std::env::temp_dir().join(format!("custom-java-{built_in}-{}.json", std::process::id()));
        std::fs::write(&list, serde_json::json!([rule]).to_string()).expect("list");
        let native = rows(&engine(&["src", "--rules", "_XPath"], list.to_str()));
        let _ = std::fs::remove_file(&list);
        let mine = rows(&engine(&["src", "--custom-rules", &format!("rules/{custom}.yaml"), "--rules", &format!("custom/{custom}")], None));
        assert!(!native.is_empty(), "{built_in} finds nothing in the fixture");
        assert_eq!(mine, native.iter().map(|row| row.replacen(&format!(" {built_in} "), &format!(" custom/{custom} "), 1)).collect::<Vec<_>>());
    }
}

#[test]
fn custom_and_xpath_rules_share_one_run() {
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("rules/all.json")).expect("rules");
    let rule = all.iter().find(|rule| rule["name"] == "AvoidSynchronizedStatement").expect("built-in rule");
    let list = std::env::temp_dir().join(format!("custom-java-shared-{}.json", std::process::id()));
    std::fs::write(&list, serde_json::json!([rule]).to_string()).expect("list");
    let found = rows(&engine(&["src", "--custom-rules", "rules/kind-synchronized.yaml", "--rules", "_XPath,custom/kind-synchronized"], list.to_str()));
    let _ = std::fs::remove_file(&list);
    let places: Vec<&str> = found.iter().map(|row| row.split(' ').next().unwrap_or_default()).collect();
    let mut rules: Vec<&str> = found.iter().map(|row| row.split(' ').nth(1).unwrap_or_default()).collect();
    rules.sort();
    assert_eq!(rules, ["AvoidSynchronizedStatement", "custom/kind-synchronized"]);
    assert_eq!(places, ["src/app/Orders.java:53:9", "src/app/Orders.java:53:9"]);
}

#[test]
fn files_globs_match_from_the_custom_rules_root_as_from_the_working_folder() {
    let folder = std::env::temp_dir().join(format!("custom-java-root-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let rule = |id: &str, files: &str| format!("id: {id}\nlanguage: java\nmessage: a synchronized block\nfiles: {{ {files} }}\nmatch: {{ kind: SynchronizedStatement }}\n");
    std::fs::write(folder.join("in-app.yaml"), rule("in-app", "include: [\"src/app/**\"]")).expect("rule");
    std::fs::write(folder.join("not-in-app.yaml"), rule("not-in-app", "exclude: [\"src/app/**\"]")).expect("rule");
    let (rules, names, sources) = (folder.display().to_string(), "custom/in-app,custom/not-in-app", format!("{ROOT}/src"));
    let from_working_folder = rows(&engine(&["src", "--custom-rules", &rules, "--rules", names], None));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args([sources.as_str(), "--custom-rules", rules.as_str(), "--rules", names, "--custom-rules-root", ROOT]);
    let from_root = rows(&command.current_dir(&folder).env_remove("NP_XPATH_RULES").output().expect("engine"));
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(from_working_folder, vec!["src/app/Orders.java:53:9 custom/in-app a synchronized block".to_string()]);
    assert_eq!(from_root, from_working_folder.iter().map(|row| format!("{ROOT}/{row}")).collect::<Vec<_>>());
}

#[test]
fn unknown_custom_rules_stop_the_run() {
    let output = engine(&["src", "--custom-rules", "rules", "--rules", "custom/none"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "nitpicker-engine: unknown rules: custom/none\n");
}

#[test]
fn rules_of_another_language_are_unknown_to_a_java_run() {
    let output = engine(&["src", "--custom-rules", "../valid", "--rules", "custom/no-axios-without-timeout"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "nitpicker-engine: unknown rules: custom/no-axios-without-timeout\n");
}

#[test]
fn java_rows_end_where_the_reported_node_ends() {
    let output = engine(&["src", "--custom-rules", "rules", "--rules", "custom/kind-synchronized"], None);
    rows(&output);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let found = &report["findings"][0];
    assert_eq!((found["endLine"].as_u64(), found["endColumn"].as_u64()), (Some(55), Some(10)));
}

#[test]
fn a_declaration_row_ends_where_the_declaration_ends_not_at_its_name() {
    let output = engine(&["src", "--custom-rules", "rules", "--rules", "custom/transactional-private"], None);
    rows(&output);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let found = &report["findings"][0];
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(22), Some(18)));
    assert_eq!((found["endLine"].as_u64(), found["endColumn"].as_u64()), (Some(22), Some(28)));
}
