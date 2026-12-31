//! The XPath rule file, the suppress marker and the custom rules' root belong to one `java` family of a
//! `java-module` request: families of one process each get their own rules, marker and `files` matching.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "nitpicker-engine-request-settings-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn rule_list(name: &str, class: &str) -> Value {
    json!([{ "name": name, "xpath": format!("//ClassDeclaration[@SimpleName='{class}']"), "message": name, "port": "", "suppress": "", "properties": {}, "include": [], "vouch": false }])
}

fn found(out: &Path, report: &str) -> Vec<String> {
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join(report)).expect("report")).expect("json");
    let mut rows: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|row| {
            format!(
                "{}:{} {}",
                Path::new(row["file"].as_str().expect("file"))
                    .file_name()
                    .expect("name")
                    .to_string_lossy(),
                row["line"],
                row["rule"].as_str().expect("rule")
            )
        })
        .collect();
    rows.sort();
    rows
}

fn module(out: &Path, families: &[Value]) -> std::process::Output {
    let request = out.join("request.json");
    std::fs::write(
        &request,
        json!({ "handBack": text(&out.join("hand-back.json")), "families": families }).to_string(),
    )
    .expect("request");
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("java-module")
        .arg(&request)
        .current_dir(std::env::temp_dir())
        .output()
        .expect("engine")
}

fn family(name: &str, arguments: &[String]) -> Value {
    json!({ "name": name, "command": "java", "arguments": arguments })
}

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

#[test]
fn each_family_has_its_own_xpath_rules_and_suppress_marker() {
    let out = scratch("rules");
    let src = out.join("src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(src.join("A.java"), "class A {} // SKIP\n").expect("source");
    std::fs::write(src.join("B.java"), "class B {} // SKIP\n").expect("source");
    let (rules_a, rules_b) = (out.join("a.json"), out.join("b.json"));
    std::fs::write(&rules_a, rule_list("NoA", "A").to_string()).expect("rules");
    std::fs::write(&rules_b, rule_list("NoB", "B").to_string()).expect("rules");
    let source = text(&src);
    let given = |report: &str, rules: &Path, extra: &[&str]| {
        let mut arguments = words(&[
            &source,
            "--rules",
            "_XPath",
            "--xpath-rules",
            &text(rules),
            "--out",
            &text(&out.join(report)),
        ]);
        arguments.extend(words(extra));
        arguments
    };
    let ran = module(
        &out,
        &[
            family(
                "skipped",
                &given("skipped.json", &rules_a, &["--suppress-marker", "SKIP"]),
            ),
            family("b", &given("b.json", &rules_b, &[])),
            family("a", &given("a.json", &rules_a, &[])),
            family(
                "a-again",
                &given("a-again.json", &rules_a, &["--suppress-marker", "OTHER"]),
            ),
        ],
    );
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(found(&out, "skipped.json"), Vec::<String>::new());
    assert_eq!(found(&out, "b.json"), vec!["B.java:1 NoB".to_string()]);
    assert_eq!(found(&out, "a.json"), vec!["A.java:1 NoA".to_string()]);
    assert_eq!(found(&out, "a-again.json"), vec!["A.java:1 NoA".to_string()]);
    let _ = std::fs::remove_dir_all(out);
}

#[test]
fn the_custom_rules_root_decides_what_a_files_glob_matches() {
    let out = scratch("root");
    let project = out.join("project");
    let src = project.join("src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(src.join("A.java"), "class A {}\n").expect("source");
    let rules = out.join("rules");
    std::fs::create_dir_all(&rules).expect("rules");
    std::fs::write(rules.join("only-src.yaml"), "id: only-src\nlanguage: java\nmessage: a class\nfiles:\n  include: [\"src/**\"]\nmatch: { kind: ClassDeclaration }\n").expect("rule");
    let (source, rules_folder) = (text(&src), text(&rules));
    let given = |report: &str, extra: &[&str]| {
        let mut arguments = words(&[
            &source,
            "--custom-rules",
            &rules_folder,
            "--rules",
            "custom/only-src",
            "--out",
            &text(&out.join(report)),
        ]);
        arguments.extend(words(extra));
        arguments
    };
    let ran = module(
        &out,
        &[
            family(
                "rooted",
                &given("rooted.json", &["--custom-rules-root", &text(&project)]),
            ),
            family(
                "elsewhere",
                &given("elsewhere.json", &["--custom-rules-root", &text(&out)]),
            ),
            family("default", &given("default.json", &[])),
            family(
                "unnormalized",
                &given(
                    "unnormalized.json",
                    &["--custom-rules-root", &format!("{}/src/..", text(&project))],
                ),
            ),
        ],
    );
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(found(&out, "rooted.json"), vec!["A.java:1 custom/only-src".to_string()]);
    assert_eq!(found(&out, "elsewhere.json"), Vec::<String>::new());
    assert_eq!(found(&out, "default.json"), Vec::<String>::new());
    assert_eq!(
        found(&out, "unnormalized.json"),
        vec!["A.java:1 custom/only-src".to_string()]
    );
    let _ = std::fs::remove_dir_all(out);
}

#[test]
fn the_xpath_rules_and_the_custom_rules_of_one_module_share_a_process_and_keep_their_findings() {
    let out = scratch("both");
    let project = out.join("project");
    let src = project.join("src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(src.join("A.java"), "class A {} // NOPMD\nclass B {}\n").expect("source");
    let rules = out.join("rules");
    std::fs::create_dir_all(&rules).expect("rules");
    std::fs::write(rules.join("classes.yaml"), "id: classes\nlanguage: java\nmessage: a class\nfiles:\n  include: [\"src/**\"]\nmatch: { kind: ClassDeclaration }\n").expect("rule");
    let list = out.join("rules.json");
    std::fs::write(
        &list,
        json!([rule_list("NoA", "A")[0], rule_list("NoB", "B")[0]]).to_string(),
    )
    .expect("rules");
    let (source, rules_folder) = (text(&src), text(&rules));
    let pmd = words(&[
        &source,
        "--rules",
        "_XPath",
        "--xpath-rules",
        &text(&list),
        "--out",
        &text(&out.join("pmd.json")),
    ]);
    let custom = words(&[
        &source,
        "--custom-rules",
        &rules_folder,
        "--custom-rules-root",
        &text(&project),
        "--rules",
        "custom/classes",
        "--out",
        &text(&out.join("custom.json")),
    ]);
    let together = module(&out, &[family("pmd", &pmd), family("custom", &custom)]);
    assert!(
        together.status.success(),
        "{}",
        String::from_utf8_lossy(&together.stderr)
    );
    assert!(
        String::from_utf8_lossy(&together.stderr).contains("parsed once for 2 lenses"),
        "{}",
        String::from_utf8_lossy(&together.stderr)
    );
    let (pmd_rows, custom_rows) = (found(&out, "pmd.json"), found(&out, "custom.json"));
    assert_eq!(pmd_rows, vec!["A.java:2 NoB".to_string()]);
    assert_eq!(
        custom_rows,
        vec![
            "A.java:1 custom/classes".to_string(),
            "A.java:2 custom/classes".to_string()
        ]
    );
    let alone = |arguments: Vec<String>| {
        Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(arguments)
            .current_dir(&project)
            .output()
            .expect("engine")
    };
    for (arguments, report) in [(pmd, "pmd.json"), (custom, "custom.json")] {
        let before = std::fs::read_to_string(out.join(report)).expect("together");
        std::fs::remove_file(out.join(report)).expect("remove");
        assert!(alone(arguments).status.success());
        assert_eq!(
            std::fs::read_to_string(out.join(report)).expect("alone"),
            before,
            "{report}"
        );
    }
    let _ = std::fs::remove_dir_all(out);
}

#[cfg(target_os = "linux")]
#[test]
fn files_shown_alike_are_checked_each_by_their_own_text() {
    use std::os::unix::ffi::OsStrExt;
    let out = scratch("shown-alike");
    let sources = out.join("src");
    std::fs::create_dir_all(&sources).expect("folder");
    let write = |name: &[u8], text: &str| {
        std::fs::write(sources.join(std::ffi::OsStr::from_bytes(name)), text).expect("source");
    };
    write(
        b"A\xe8.java",
        "class First {\n  boolean same(String s) {\n    return s == \"x\";\n  }\n}\n",
    );
    write(b"A\xe9.java", "class Second {\n  void run() {}\n}\n");
    let family = json!({
        "name": "spotbugs",
        "command": "java",
        "arguments": [text(&sources), "--rules", "_SpotBugs", "--out", text(&out.join("found.json"))],
    });
    assert!(module(&out, &[family]).status.success());
    assert_eq!(
        found(&out, "found.json"),
        ["A\u{FFFD}.java:3 ES_COMPARING_PARAMETER_STRING_WITH_EQ"]
    );
    std::fs::remove_dir_all(&out).expect("removed");
}

#[test]
fn shared_xpath_rules_keep_each_modules_include_and_exclude_scopes() {
    let out = scratch("per-module-scopes");
    let main_dir = out.join("mod-a").join("src").join("main");
    let test_dir = out.join("mod-a").join("src").join("test");
    std::fs::create_dir_all(&main_dir).expect("main");
    std::fs::create_dir_all(&test_dir).expect("test");
    std::fs::write(main_dir.join("MainA.java"), "class MainA {}\n").expect("main source");
    std::fs::write(test_dir.join("TestA.java"), "class TestA {}\n").expect("test source");
    let test_pattern = format!(
        "{}.*",
        regex::escape(&format!("{}{}", text(&test_dir), std::path::MAIN_SEPARATOR))
    );
    let rules_exclude_test = out.join("exclude-test.json");
    let rules_include_test = out.join("include-test.json");
    let rule = |include: &[&str], exclude: &[&str]| {
        json!([{
            "name": "AnyClass",
            "xpath": "//ClassDeclaration",
            "message": "class",
            "port": "",
            "suppress": "",
            "properties": {},
            "include": include,
            "exclude": exclude,
            "vouch": false
        }])
        .to_string()
    };
    std::fs::write(&rules_exclude_test, rule(&[], &[&test_pattern])).expect("rules 1");
    std::fs::write(&rules_include_test, rule(&[&test_pattern], &[".*"])).expect("rules 2");
    let root = text(&out.join("mod-a"));
    let ran = module(
        &out,
        &[
            family(
                "main-only",
                &words(&[
                    &root,
                    "--rules",
                    "_XPath",
                    "--xpath-rules",
                    &text(&rules_exclude_test),
                    "--out",
                    &text(&out.join("main-only.json")),
                ]),
            ),
            family(
                "test-only",
                &words(&[
                    &root,
                    "--rules",
                    "_XPath",
                    "--xpath-rules",
                    &text(&rules_include_test),
                    "--out",
                    &text(&out.join("test-only.json")),
                ]),
            ),
        ],
    );
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(found(&out, "main-only.json"), vec!["MainA.java:1 AnyClass".to_string()]);
    assert_eq!(found(&out, "test-only.json"), vec!["TestA.java:1 AnyClass".to_string()]);
    let _ = std::fs::remove_dir_all(out);
}

#[test]
fn each_family_answers_its_own_checkstyle_modules() {
    let out = scratch("checkstyle-modules");
    std::fs::write(out.join("A.java"), "class A {\n}\n").expect("source");
    let checked = |name: &str, format: &str| {
        let modules = out.join(format!("{name}-modules.json"));
        let list = json!([{ "name": "Regexp", "properties": { "format": format, "illegalPattern": "true" } }]);
        std::fs::write(&modules, list.to_string()).expect("modules");
        family(
            name,
            &words(&[
                &text(&out),
                "--rules",
                "CheckstyleAdded",
                "--checkstyle-modules",
                &text(&modules),
                "--out",
                &text(&out.join(format!("{name}.json"))),
            ]),
        )
    };
    let ran = module(&out, &[checked("first", "class"), checked("second", "[}]")]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let regexp = "com.puppycrawl.tools.checkstyle.checks.regexp.RegexpCheck";
    assert_eq!(found(&out, "first.json"), vec![format!("A.java:1 {regexp}")]);
    assert_eq!(found(&out, "second.json"), vec![format!("A.java:2 {regexp}")]);
    let _ = std::fs::remove_dir_all(out);
}
