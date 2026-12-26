//! Java custom rules run in the Java pass on PMD's tree: `tests/fixtures/custom-rules/java/rules` against
//! `src/`, with the rows listed in `expected.txt`; a rule written with `xpath:` gives the rows of the built-in
//! XPath rule it copies.
use std::process::{Command, Output};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/custom-rules/java");

fn engine(args: &[&str], xpath_rules: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(args).current_dir(ROOT);
    if let Some(path) = xpath_rules {
        command.arg("--xpath-rules").arg(path);
    }
    command.output().expect("engine")
}

fn rows(output: &Output) -> Vec<String> {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let findings = report["findings"].as_array().expect("findings");
    findings
        .iter()
        .map(|found| {
            format!(
                "{}:{}:{} {} {}",
                found["file"].as_str().unwrap_or_default(),
                found["line"],
                found["column"],
                found["rule"].as_str().unwrap_or_default(),
                found["message"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

fn ids() -> String {
    let mut names: Vec<String> = std::fs::read_dir(format!("{ROOT}/rules"))
        .expect("rules")
        .map(|entry| {
            format!(
                "custom/{}",
                entry.expect("entry").file_name().to_string_lossy().replace(".yaml", "")
            )
        })
        .collect();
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
    let found = rows(&engine(
        &["src", "--custom-rules", "rules", "--rules", "custom/kind-synchronized"],
        None,
    ));
    assert_eq!(
        found,
        vec!["src/app/Orders.java:53:9 custom/kind-synchronized a synchronized block".to_string()]
    );
}

#[test]
fn an_xpath_rule_gives_the_rows_of_the_built_in_rule() {
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("rules/all.json")).expect("rules");
    for (built_in, custom) in [
        ("DoNotThrowExceptionInFinally", "throw-in-finally"),
        ("UseProperClassLoader", "class-loader"),
    ] {
        let rule = all.iter().find(|rule| rule["name"] == built_in).expect("built-in rule");
        let list = std::env::temp_dir().join(format!("custom-java-{built_in}-{}.json", std::process::id()));
        std::fs::write(&list, serde_json::json!([rule]).to_string()).expect("list");
        let native = rows(&engine(&["src", "--rules", "_XPath"], list.to_str()));
        let _ = std::fs::remove_file(&list);
        let mine = rows(&engine(
            &[
                "src",
                "--custom-rules",
                &format!("rules/{custom}.yaml"),
                "--rules",
                &format!("custom/{custom}"),
            ],
            None,
        ));
        assert!(!native.is_empty(), "{built_in} finds nothing in the fixture");
        assert_eq!(
            mine,
            native
                .iter()
                .map(|row| row.replacen(&format!(" {built_in} "), &format!(" custom/{custom} "), 1))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn custom_and_xpath_rules_share_one_run() {
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("rules/all.json")).expect("rules");
    let rule = all
        .iter()
        .find(|rule| rule["name"] == "AvoidSynchronizedStatement")
        .expect("built-in rule");
    let list = std::env::temp_dir().join(format!("custom-java-shared-{}.json", std::process::id()));
    std::fs::write(&list, serde_json::json!([rule]).to_string()).expect("list");
    let found = rows(&engine(
        &[
            "src",
            "--custom-rules",
            "rules/kind-synchronized.yaml",
            "--rules",
            "_XPath,custom/kind-synchronized",
        ],
        list.to_str(),
    ));
    let _ = std::fs::remove_file(&list);
    let places: Vec<&str> = found
        .iter()
        .map(|row| row.split(' ').next().unwrap_or_default())
        .collect();
    let mut rules: Vec<&str> = found
        .iter()
        .map(|row| row.split(' ').nth(1).unwrap_or_default())
        .collect();
    rules.sort_unstable();
    assert_eq!(rules, ["AvoidSynchronizedStatement", "custom/kind-synchronized"]);
    assert_eq!(places, ["src/app/Orders.java:53:9", "src/app/Orders.java:53:9"]);
}

#[test]
fn unknown_custom_rules_stop_the_run() {
    let output = engine(&["src", "--custom-rules", "rules", "--rules", "custom/none"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "nitpicker-engine: unknown rules: custom/none\n"
    );
}

#[test]
fn rules_of_another_language_are_unknown_to_a_java_run() {
    let output = engine(
        &[
            "src",
            "--custom-rules",
            "../valid",
            "--rules",
            "custom/no-axios-without-timeout",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "nitpicker-engine: unknown rules: custom/no-axios-without-timeout\n"
    );
}

#[test]
fn java_rows_end_where_the_reported_node_ends() {
    let output = engine(
        &["src", "--custom-rules", "rules", "--rules", "custom/kind-synchronized"],
        None,
    );
    rows(&output);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let found = &report["findings"][0];
    assert_eq!(
        (found["endLine"].as_u64(), found["endColumn"].as_u64()),
        (Some(55), Some(10))
    );
}

#[test]
fn a_declaration_row_ends_where_the_declaration_ends_not_at_its_name() {
    let output = engine(
        &[
            "src",
            "--custom-rules",
            "rules",
            "--rules",
            "custom/transactional-private",
        ],
        None,
    );
    rows(&output);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let found = &report["findings"][0];
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(22), Some(18)));
    assert_eq!(
        (found["endLine"].as_u64(), found["endColumn"].as_u64()),
        (Some(22), Some(28))
    );
}

#[test]
fn an_xpath_rule_says_when_it_reads_what_the_engine_does_not_record() {
    let ways = [
        "(//Block|//StringLiteral)[@Empty = true()]",
        "//*[self::Block][@Empty = true()]",
        "//*[@Empty = true()]",
        "//ReturnStatement/..[@Empty = true()]",
        "for $block in //Block return $block[@Empty = true()]",
        "let $blocks := //Block return $blocks[@Empty = true()]",
        "//*[some $block in self::Block satisfies $block/@Empty]",
    ];
    let folder = std::env::temp_dir().join(format!("custom-java-unrecorded-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    for (index, query) in ways.iter().enumerate() {
        let rule = folder.join(format!("way-{index}.yaml"));
        std::fs::write(
            &rule,
            format!("id: way-{index}\nlanguage: java\nmessage: found\nmatch:\n  xpath: \"{query}\"\n"),
        )
        .expect("rule");
        let found = rows(&engine(
            &[
                "src/app/Orders.java",
                "--custom-rules",
                rule.to_str().expect("path"),
                "--rules",
                &format!("custom/way-{index}"),
            ],
            None,
        ));
        let told = |row: &String| row.contains(&format!(" !custom/way-{index} the engine does not record @Empty on "));
        assert!(found.len() == 1 && told(&found[0]), "{query}: {found:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_xpath_rule_reads_what_pmd_gives_every_node() {
    let file = std::env::temp_dir().join(format!("Defaults-{}.java", std::process::id()));
    std::fs::write(&file, "class Defaults {\n    java.lang.String s;\n    void m() {\n        outer: for (;;) { break outer; }\n        for (;;) { break; }\n    }\n}\n").expect("source");
    let lines = |query: &str| {
        let rule = file.with_extension("yaml");
        std::fs::write(
            &rule,
            format!("id: q\nlanguage: java\nmessage: found\nmatch:\n  xpath: \"{query}\"\n"),
        )
        .expect("rule");
        let found = rows(&engine(
            &[
                file.to_str().expect("path"),
                "--custom-rules",
                rule.to_str().expect("path"),
                "--rules",
                "custom/q",
            ],
            None,
        ));
        let _ = std::fs::remove_file(rule);
        found
            .iter()
            .map(|row| row.split(':').nth(1).unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(lines("//BreakStatement[@Label]"), ["4", "5"]);
    assert_eq!(lines("//BreakStatement[@Label = '']"), ["5"]);
    assert_eq!(lines("//ClassType[@PackageQualifier = '']"), [] as [&str; 0]);
    assert_eq!(lines("//ClassType[@FullyQualified = true()]"), ["2"]);
    assert_eq!(lines("//VariableId[@EnumConstant = false()]"), ["2"]);
    let _ = std::fs::remove_file(&file);
}
