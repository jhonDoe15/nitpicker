//! What the `structure` runner of `typescript-runner` finds over the modules of a project, called as nitpicker calls it.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn write(root: &Path, file: &str, text: &str) -> PathBuf {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(&path, text).expect("file");
    path
}

/// Rule, path, identity and message of each finding of a project, its metrics left out.
fn findings(name: &str, files: &[(&str, &str)]) -> Vec<[String; 4]> {
    let root = std::env::temp_dir().join(format!("nitpicker-structure-{name}-{}", std::process::id()));
    files.iter().for_each(|(file, text)| {
        write(&root, file, text);
    });
    let mut listed: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    listed.sort_unstable();
    let code: Vec<&str> = listed.iter().copied().filter(|file| file.starts_with("src/")).collect();
    let policy = json!({ "layout": { "sourceRoots": ["src"], "testRoots": [] } });
    let request = json!({
        "runner": "structure",
        "analyzer": "structure",
        "projectRoot": root,
        "liveProjectRoot": root,
        "policy": write(&root, "in/policy.json", &policy.to_string()),
        "files": write(&root, "in/files.json", &json!({ "all": listed, "roots": { "src": code }, "missing": [] }).to_string()),
        "facts": { "baseline": {} },
    });
    let request = write(&root, "in/request.json", &request.to_string());
    let out = root.join("in/out.json");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-runner", "--request"])
        .arg(&request)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let report: Value = serde_json::from_slice(&std::fs::read(&out).expect("a report")).expect("json");
    std::fs::remove_dir_all(&root).expect("remove");
    let text = |row: &Value, key: &str| row[key].as_str().expect("text").to_string();
    let rows = report["findings"].as_array().expect("findings").iter();
    let rows = rows.filter(|row| row["metric"].is_null() && row["metrics"].is_null());
    rows.map(|row| ["rule", "path", "identity", "message"].map(|key| text(row, key)))
        .collect()
}

fn places(rows: &[[String; 4]]) -> Vec<[&str; 3]> {
    rows.iter()
        .map(|[rule, path, identity, _]| [&**rule, &**path, &**identity])
        .collect()
}

/// The path of a module says nothing about the code; where its name leads does.
#[test]
fn functions_that_read_the_same_things_are_copies() {
    let paid = |import: &str| format!("{import}\nexport const paid = (n: number) => n * rate;\npaid(1);\n");
    let from = |module: &str| paid(&format!("import {{ rate }} from '{module}';"));
    let [near, sibling, alias, gone, own] = [
        from("./lib/rates"),
        from("./rates.js"),
        from("@lib/rates"),
        from("./gone"),
        paid("const rate = 2;"),
    ];
    let rows = findings(
        "keys",
        &[
            (
                "tsconfig.json",
                r#"{ "compilerOptions": { "paths": { "@lib/*": ["./src/lib/*"] } } }"#,
            ),
            ("src/lib/rates.ts", "export const rate = 2;\n"),
            ("src/a.ts", &near),
            ("src/lib/b.ts", &sibling),
            ("src/c.ts", &alias),
            ("src/d.ts", &gone),
            ("src/e.ts", &own),
        ],
    );
    let copy = |path| ["duplicate-definition", path, "duplicate:paid"];
    assert_eq!(places(&rows), ["src/a.ts", "src/c.ts", "src/lib/b.ts"].map(copy));
}

/// `b.ts` passes the name on as another one, and a default import has the name its importer gives it.
#[test]
fn a_name_is_followed_through_the_modules_that_pass_it_on() {
    let rows = findings(
        "links",
        &[
            ("src/a.ts", "export const load = (id: string) => id.trim();\n"),
            (
                "src/b.ts",
                "import { fetchAll as all } from './c';\nexport { all as load };\n",
            ),
            ("src/c.ts", "export function fetchAll() { return [1]; }\n"),
            (
                "src/main.ts",
                "import { load } from './a';\nimport { load as other } from './b';\nload(other());\n",
            ),
        ],
    );
    let collision = |path| ["exported-name-collision", path, "collision:load"];
    assert_eq!(places(&rows), ["src/a.ts", "src/c.ts"].map(collision));
}

#[test]
fn a_file_without_a_tree_is_named_once_and_stops_no_other() {
    let copy = "export const paid = (n: number) => n * 2;\npaid(1);\n";
    let rows = findings(
        "broken",
        &[
            (
                "src/broken.ts",
                "export const paid = (n: number) => n * 2;\nlet x = ;\n",
            ),
            ("src/a\ttab.ts", copy),
            ("src/b.ts", copy),
        ],
    );
    let found: Vec<[&str; 2]> = rows.iter().map(|[rule, path, ..]| [&**rule, &**path]).collect();
    let expected = [
        ["unparsed-file", "src/broken.ts"],
        ["duplicate-definition", "src/a\ttab.ts"],
        ["duplicate-definition", "src/b.ts"],
    ];
    assert_eq!(found, expected);
}

/// A framework calls a default export and the handler of an HTTP method by its name, so neither counts as a part that
/// modules repeat, however it is exported.
#[test]
fn modules_that_repeat_parts_are_found_across_files() {
    let source = |word: &str, last: &str| {
        let body = "{ const out = []; for (const row of rows) { if (row > 2) { out.push(row * 3); } } return out; }";
        format!(
            "export const LIMIT = 40;\nexport type Settings = {{ {word}: string }};\n\
             export function {word}Rows(rows: number[]) {body}\n\
             export function {word}Files(rows: number[]) {body}\nfunction own(rows: number[]) {body}\n{last}\n"
        )
    };
    let parts = |last: &str| -> String {
        let texts = ["go", "java", "rust"].map(|word| (format!("src/{word}/{word}.ts"), source(word, last)));
        let files: Vec<(&str, &str)> = texts.iter().map(|(file, text)| (&**file, &**text)).collect();
        let rows = findings("families", &files);
        let found: Vec<[String; 4]> = rows
            .into_iter()
            .filter(|[rule, ..]| rule == "parallel-modules")
            .collect();
        assert_eq!(found.len(), 3, "{last}");
        found[0][3].clone()
    };
    let named = parts("");
    let as_default = parts("export { own as default };");
    let as_handler = parts("export { own as GET };");
    assert_ne!(named, as_default);
    assert_eq!(as_default, as_handler);
}
