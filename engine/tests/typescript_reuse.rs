//! Runs the engine on TypeScript fixtures and compares the definitions, imports, exports and near-duplicate units it reads with what
//! the Node analyzer read from the same files. Half surrogate pairs are compared as written: JSON readers reject them. The expected file comes from `parity/typescript-reuse-expected.mts`.
use std::path::Path;
use std::process::Command;

#[test]
fn reuse_facts_match_the_node_analyzer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-reuse");
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-reuse-{}.tsv", std::process::id()));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-reuse-{}.jsonl", std::process::id()));
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("typescript-reuse")
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let read = |path: &Path| -> Vec<serde_json::Value> {
        std::fs::read_to_string(path)
            .expect("report")
            .replace("\\\\", "<backslash>")
            .replace("\\ud", "<half>")
            .lines()
            .map(|line| serde_json::from_str(line).expect("json"))
            .collect()
    };
    let mut found = read(&out);
    assert_eq!(
        found.remove(0)["command"],
        "typescript-reuse",
        "the first line is the header"
    );
    let expected = read(&root.join("expected").join("typescript-reuse.jsonl"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    assert_eq!(found.len(), expected.len());
    for (found, expected) in found.iter().zip(&expected) {
        for key in [
            "definitions",
            "imports",
            "dynamicImports",
            "exports",
            "jsxTags",
            "nearDuplicateUnits",
        ] {
            assert_eq!(found[key], expected[key], "{key} of {} differ", expected["path"]);
        }
    }
    let definitions: usize = expected
        .iter()
        .map(|file| file["definitions"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(definitions > 30);
    let units: usize = expected
        .iter()
        .map(|file| file["nearDuplicateUnits"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(units > 30);
}

#[test]
fn files_the_engine_cannot_read_like_the_compiler_are_marked() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-unparsed-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let sources = [
        ("broken.ts", "function a() { return 1 }\nlet x = ;\n"),
        ("html.js", "function f(r) { var q = 1 <!-- note\n return r.test(q) }\n"),
        ("fine.js", "function g() { return 1 }\n"),
    ];
    let mut lines = Vec::new();
    for (name, text) in sources {
        std::fs::write(folder.join(name), text).expect("source");
        lines.push(format!("{}\t{name}", folder.join(name).display()));
    }
    let list = folder.join("list.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("typescript-reuse")
        .arg("--files")
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&folder);
    let facts: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    let handed_back: Vec<Option<&str>> = facts.iter().map(|line| line["handBack"]["file"].as_str()).collect();
    assert_eq!(handed_back, [Some("broken.ts"), Some("html.js"), None]);
    assert!(
        facts[..2]
            .iter()
            .all(|line| line["handBack"]["reason"] == "unparsed" && line["handBack"]["detail"].is_string())
    );
    assert_eq!(facts[2]["definitions"].as_array().map(Vec::len), Some(1));
}

/// `--compact` says the same about each definition in another shape, so the whole form is what it is held to.
#[test]
fn compact_definitions_hold_what_the_whole_ones_hold() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-compact-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let source = "import { gone } from './gone';\nconst step = 2;\nexport const twice = (n: number) => gone(n * step);\n\
                  export const odd = 'a\u{7f}b';\n";
    std::fs::write(folder.join("a.ts"), source).expect("source");
    let list = folder.join("list.tsv");
    std::fs::write(&list, format!("{}\ta.ts", folder.join("a.ts").display())).expect("list");
    let facts = |flag: &str| -> serde_json::Value {
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-reuse", flag, "--files"])
            .arg(&list)
            .output()
            .expect("engine runs");
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        serde_json::from_str(text.lines().nth(1).expect("a file")).expect("json")
    };
    let (whole, compact) = (facts("--without-units"), facts("--compact"));
    let _ = std::fs::remove_dir_all(&folder);
    let tokens = |definition: &serde_json::Value| -> serde_json::Value {
        definition["code"].as_str().map_or_else(
            || definition["tokens"].clone(),
            |code| code.split('\u{7f}').collect::<Vec<_>>().into(),
        )
    };
    let read = |facts: &serde_json::Value| -> Vec<serde_json::Value> {
        let definitions = facts["definitions"].as_array().expect("definitions");
        definitions.iter().map(tokens).collect()
    };
    assert_eq!(read(&compact), read(&whole));
    let odd = &compact["definitions"][2];
    assert_eq!((odd["name"].as_str(), odd["code"].is_null()), (Some("odd"), true));
    let imports = serde_json::json!([{ "name": "gone", "specifier": "./gone", "imported": "gone" }]);
    assert_eq!(compact["definitions"][1]["imports"], imports);
}
