//! `java-module` answers every family of a module in one process with the files each family's own command writes:
//! the `java` lenses and `java-structure` on one shared visit, the other families after it, and
//! `--debug module-view=separate` one after another. A family that stops is handed back alone.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-module-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

fn engine(arguments: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .output()
        .expect("engine runs")
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// The families of a module with a main and a test source set, writing into `out`: their names, commands, arguments
/// and the files each writes.
fn families(out: &Path) -> Vec<(&'static str, &'static str, Vec<String>, Vec<PathBuf>)> {
    let project = tests().join("fixtures/java-structure");
    let main = project.join("src/main/java/demo");
    let test = tests().join("fixtures/catches/p");
    let mut main_files: Vec<String> = std::fs::read_dir(&main)
        .expect("main")
        .map(|entry| text(&entry.expect("entry").path()))
        .collect();
    main_files.sort();
    let mut test_files: Vec<String> = std::fs::read_dir(&test)
        .expect("test")
        .map(|entry| text(&entry.expect("entry").path()))
        .collect();
    test_files.sort();
    let main_list = out.join("main.txt");
    std::fs::write(&main_list, main_files.join("\n")).expect("list");
    let both_list = out.join("both.txt");
    std::fs::write(&both_list, [main_files.clone(), test_files].concat().join("\n")).expect("list");
    let relative: Vec<String> = main_files
        .iter()
        .map(|file| {
            file.strip_prefix(&format!("{}/", text(&project)))
                .expect("inside")
                .to_string()
        })
        .collect();
    let design_list = out.join("design.txt");
    std::fs::write(&design_list, relative.join("\n")).expect("list");
    let classes = out.join("classes");
    std::fs::create_dir_all(classes.join("main")).expect("folder");
    std::fs::create_dir_all(classes.join("unit")).expect("folder");
    let at = |name: &str| out.join(name);
    let strings = |items: &[&str]| items.iter().map(ToString::to_string).collect::<Vec<String>>();
    let xpath = text(&tests().join("rules/all.json"));
    vec![
        (
            "pmd-main",
            "java",
            [
                strings(&[
                    "--files",
                    &text(&main_list),
                    "--rules",
                    "_XPath",
                    "--xpath-rules",
                    &xpath,
                    "--out",
                ]),
                vec![text(&at("pmd-main.json"))],
            ]
            .concat(),
            vec![at("pmd-main.json")],
        ),
        (
            "pmd-test",
            "java",
            strings(&[
                "--files",
                &text(&both_list),
                "--rules",
                "_XPath",
                "--xpath-rules",
                &xpath,
                "--xpath-only",
                "CatchOnlyLogsOrReturnsDefault,LogAndRethrow",
                "--out",
                &text(&at("pmd-test.json")),
            ]),
            vec![at("pmd-test.json")],
        ),
        (
            "errorprone",
            "java",
            strings(&[
                "--files",
                &text(&both_list),
                "--rules",
                "_ErrorProne",
                "--main-roots",
                &text(&main),
                "--out",
                &text(&at("errorprone.json")),
            ]),
            vec![at("errorprone.json")],
        ),
        (
            "spotbugs",
            "java",
            strings(&[
                "--files",
                &text(&both_list),
                "--rules",
                "_SpotBugs",
                "--out",
                &text(&at("spotbugs.json")),
            ]),
            vec![at("spotbugs.json")],
        ),
        (
            "own",
            "java",
            strings(&[
                &text(&main),
                "--duplicates",
                "20",
                "--xpath-rules",
                &xpath,
                "--out",
                &text(&at("own.json")),
            ]),
            vec![at("own.json")],
        ),
        (
            "structure",
            "java-structure",
            strings(&[
                "--structure",
                &text(&at("structure.json")),
                "--classes",
                &text(&at("structure-classes.json")),
                "--project",
                &text(&project),
                "src/main/java",
            ]),
            vec![at("structure.json"), at("structure-classes.json")],
        ),
        (
            "cpd",
            "cpd",
            strings(&["--report", &text(&at("cpd.xml")), "--tokens", "20", &text(&main)]),
            vec![at("cpd.xml")],
        ),
        (
            "reuse",
            "java-reuse",
            strings(&["--files", &text(&main_list), "--out", &text(&at("reuse.jsonl"))]),
            vec![at("reuse.jsonl")],
        ),
        (
            "design",
            "java-design-facts",
            strings(&[
                "--out",
                &text(&at("design.json")),
                "--project",
                &text(&project),
                "--files",
                &text(&design_list),
            ]),
            vec![at("design.json")],
        ),
        (
            "spring",
            "spring-arch",
            strings(&[
                &text(&at("spring.json")),
                &text(&classes.join("main")),
                &text(&classes.join("unit")),
            ]),
            vec![at("spring.json")],
        ),
    ]
}

fn settings(debug: &[&str]) -> Vec<String> {
    let mut given = Vec::new();
    for switch in debug {
        given.extend(["--debug".to_string(), switch.to_string()]);
    }
    given
}

/// Each family run as its own command: its exit status and the files it wrote, by family.
fn separately(out: &Path, debug: &[&str]) -> Vec<(i32, Vec<Option<String>>)> {
    families(out)
        .into_iter()
        .map(|(_, command, arguments, written)| {
            let ran = engine(&[settings(debug), vec![command.to_string()], arguments].concat());
            (
                ran.status.code().expect("status"),
                written.iter().map(|file| std::fs::read_to_string(file).ok()).collect(),
            )
        })
        .collect()
}

/// The families in one `java-module` call: the hand-back file and the files each family wrote.
fn together(out: &Path, debug: &[&str]) -> (Value, Vec<Vec<Option<String>>>, String) {
    let listed = families(out);
    let families: Vec<Value> = listed
        .iter()
        .map(|(name, command, arguments, _)| json!({ "name": name, "command": command, "arguments": arguments }))
        .collect();
    let request = json!({
        "handBack": text(&out.join("hand-back.json")),
        "families": families,
    });
    let request_file = out.join("request.json");
    std::fs::write(&request_file, request.to_string()).expect("request");
    let ran = engine(&[settings(debug), vec!["java-module".to_string(), text(&request_file)]].concat());
    let stderr = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(ran.status.success(), "{stderr}");
    let hand_back = serde_json::from_str(&std::fs::read_to_string(out.join("hand-back.json")).expect("hand-back file"))
        .expect("json");
    (
        hand_back,
        listed
            .iter()
            .map(|(.., written)| written.iter().map(|file| std::fs::read_to_string(file).ok()).collect())
            .collect(),
        stderr,
    )
}

fn handed_back(hand_back: &Value) -> Vec<(String, i64)> {
    let families = hand_back["families"].as_array().expect("families");
    families
        .iter()
        .map(|family| {
            (
                family["name"].as_str().expect("name").to_string(),
                family["status"].as_i64().expect("status"),
            )
        })
        .collect()
}

#[test]
fn one_module_request_writes_what_each_family_writes_on_its_own() {
    let out = scratch("same");
    let alone = separately(&out, &[]);
    assert!(
        alone
            .iter()
            .all(|(status, files)| *status == 0 && files.iter().all(Option::is_some)),
        "{alone:?}"
    );
    let (hand_back, shared, stderr) = together(&scratch("same-shared"), &[]);
    assert_eq!(hand_back["command"], "java-module");
    assert_eq!(handed_back(&hand_back), Vec::new());
    assert!(
        stderr.contains("each outlined once and parsed once for 5 lenses and the structure"),
        "{stderr}"
    );
    let (_, one_by_one, _) = together(&scratch("same-separate"), &["module-view=separate"]);
    let renamed = |files: Vec<Vec<Option<String>>>, from: &str| -> Vec<Vec<Option<String>>> {
        files
            .into_iter()
            .map(|written| {
                written
                    .into_iter()
                    .map(|file| file.map(|text| text.replace(from, "OUT")))
                    .collect()
            })
            .collect()
    };
    let expected = renamed(alone.into_iter().map(|(_, files)| files).collect(), &text(&out));
    assert_eq!(renamed(shared, &text(&scratch_name("same-shared"))), expected);
    assert_eq!(renamed(one_by_one, &text(&scratch_name("same-separate"))), expected);
    for name in ["same", "same-shared", "same-separate"] {
        let _ = std::fs::remove_dir_all(scratch_name(name));
    }
}

fn scratch_name(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-module-{name}-{}", std::process::id()))
}

/// With every pass failing on one file, the structure family stops whole and is handed back with the status its
/// own command exits with; the `java` families keep their reports, which hand that file back as their own calls do.
#[test]
fn a_family_that_stops_is_handed_back_alone() {
    let debug = ["test-panic=Flow.java"];
    let out = scratch("panic");
    let alone = separately(&out, &debug);
    let (hand_back, shared, _) = together(&scratch("panic-shared"), &debug);
    let names = families(&scratch("panic-names"));
    let stopped: Vec<(String, i64)> = alone
        .iter()
        .zip(&names)
        .filter(|((status, _), _)| *status != 0)
        .map(|((status, _), (name, ..))| (name.to_string(), i64::from(*status)))
        .collect();
    assert!(stopped.contains(&("structure".to_string(), 3)), "{stopped:?}");
    assert!(stopped.len() < names.len() - 3, "{stopped:?}");
    assert_eq!(handed_back(&hand_back), stopped);
    for (((status, expected), found), (name, ..)) in alone.into_iter().zip(shared).zip(names) {
        if status != 0 {
            continue;
        }
        let rename = |files: Vec<Option<String>>, from: &Path| {
            files
                .into_iter()
                .map(|file| file.map(|text| text.replace(&self::text(from), "OUT")))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rename(found, &scratch_name("panic-shared")),
            rename(expected, &out),
            "{name}"
        );
    }
    for name in ["panic", "panic-shared", "panic-names"] {
        let _ = std::fs::remove_dir_all(scratch_name(name));
    }
}

/// A family whose arguments are wrong is handed back with the usage status; the rest still run.
#[test]
fn a_usage_error_ends_its_family_alone() {
    let out = scratch("usage");
    let request = json!({
        "handBack": text(&out.join("hand-back.json")),
        "families": [
            { "name": "wrong", "command": "java-structure", "arguments": ["--no-such-flag"] },
            { "name": "reuse", "command": "java-reuse", "arguments": ["--files", text(&out.join("none.txt")), "--out", text(&out.join("reuse.jsonl"))] },
            { "name": "cpd", "command": "cpd", "arguments": ["--report", text(&out.join("cpd.xml")), text(&tests().join("fixtures/java-structure"))] },
        ],
    });
    std::fs::write(out.join("none.txt"), "").expect("list");
    std::fs::write(out.join("request.json"), request.to_string()).expect("request");
    let ran = engine(&["java-module".to_string(), text(&out.join("request.json"))]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let hand_back: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("hand-back.json")).expect("file")).expect("json");
    assert_eq!(handed_back(&hand_back), vec![("wrong".to_string(), 2)]);
    assert!(out.join("reuse.jsonl").is_file() && out.join("cpd.xml").is_file());
    let _ = std::fs::remove_dir_all(out);
}

/// The flags of one family do not go on the command line, and a build-wide setting in a family must repeat it.
#[test]
fn request_flags_belong_to_their_family() {
    let out = scratch("flags");
    let file = out.join("request.json");
    std::fs::write(
        &file,
        json!({ "handBack": text(&out.join("h.json")), "families": [] }).to_string(),
    )
    .expect("request");
    let ran = engine(&[
        "--errorprone-only".into(),
        "A".into(),
        "java-module".into(),
        text(&file),
    ]);
    assert_eq!(ran.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&ran.stderr).contains("--errorprone-only is a setting of one family"));
    let family = json!({ "name": "x", "command": "java", "arguments": ["--slow-files", "5", "Some.java"] });
    std::fs::write(
        &file,
        json!({ "handBack": text(&out.join("h.json")), "families": [family] }).to_string(),
    )
    .expect("request");
    let ran = engine(&["java-module".into(), text(&file)]);
    assert_eq!(ran.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&ran.stderr).contains("--slow-files differs from the command line"));
    let _ = std::fs::remove_dir_all(out);
}

/// A file the structure facts cannot describe stops the structure family after the shared visit; it is
/// handed back alone with its own command's status, and the lens on the same file keeps its report.
#[test]
fn a_file_the_structure_facts_cannot_describe_ends_that_family_alone() {
    let out = scratch("undescribed");
    let sources = out.join("src");
    std::fs::create_dir_all(&sources).expect("folder");
    let source = "class A { void f( { } }\n";
    std::fs::write(sources.join("A.java"), source).expect("source");
    let structure = [
        "--structure",
        "s.json",
        "--classes",
        "c.json",
        "--project",
        &text(&out),
        "src",
    ]
    .map(|item| {
        item.replace("s.json", &text(&out.join("s.json")))
            .replace("c.json", &text(&out.join("c.json")))
    });
    let alone = engine(&[vec!["java-structure".to_string()], structure.to_vec()].concat());
    assert_eq!(alone.status.code(), Some(3));
    let request = json!({
        "handBack": text(&out.join("hand-back.json")),
        "families": [
            { "name": "own", "command": "java", "arguments": [text(&sources), "--out", text(&out.join("own.json"))] },
            { "name": "structure", "command": "java-structure", "arguments": structure },
        ],
    });
    std::fs::write(out.join("request.json"), request.to_string()).expect("request");
    let ran = engine(&["java-module".to_string(), text(&out.join("request.json"))]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let hand_back: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("hand-back.json")).expect("file")).expect("json");
    assert_eq!(handed_back(&hand_back), vec![("structure".to_string(), 3)]);
    assert!(
        hand_back["families"][0]["reason"]
            .as_str()
            .expect("reason")
            .contains("A.java: syntax error")
    );
    assert!(out.join("own.json").is_file() && !out.join("s.json").exists());
    let _ = std::fs::remove_dir_all(out);
}

#[test]
fn a_hand_back_names_every_problem_of_the_rule_files() {
    let out = scratch("problems");
    let rules = out.join("rules");
    std::fs::create_dir_all(&rules).expect("folder");
    std::fs::write(rules.join("first.yml"), "id: first\nlanguage: java\nmatch: [\n").expect("rule");
    std::fs::write(rules.join("second.yml"), "id: second\nlanguage: java\nmatch: [\n").expect("rule");
    std::fs::write(out.join("A.java"), "class A {}\n").expect("source");
    let arguments = [
        text(&out.join("A.java")),
        "--custom-rules".into(),
        text(&rules),
        "--rules".into(),
        "custom/first".into(),
        "--out".into(),
        text(&out.join("report.json")),
    ];
    let family = json!({ "name": "own", "command": "java", "arguments": arguments });
    std::fs::write(
        out.join("request.json"),
        json!({ "handBack": text(&out.join("h.json")), "families": [family] }).to_string(),
    )
    .expect("request");
    let ran = engine(&["java-module".into(), text(&out.join("request.json"))]);
    let hand_back: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("h.json")).expect("file")).expect("json");
    let alone = engine(&[vec!["java".to_string()], arguments.to_vec()].concat());
    let _ = std::fs::remove_dir_all(out);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let reason = hand_back["families"][0]["reason"].as_str().expect("reason");
    assert!(
        reason.contains("first.yml") && reason.contains("second.yml"),
        "{hand_back}"
    );
    assert_eq!(format!("{reason}\n"), String::from_utf8_lossy(&alone.stderr));
}
