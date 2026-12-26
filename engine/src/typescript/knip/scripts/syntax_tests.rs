use super::workspace_scripts;
use serde_json::{Value, json};
use std::path::Path;

fn specifiers(answer: &Value) -> Vec<String> {
    let list = answer["inputs"].as_array().expect("inputs");
    list.iter()
        .map(|input| format!("{}:{}", input["type"].as_str().unwrap_or("?"), input["specifier"]))
        .collect()
}

fn scripts(dir: &Path, scripts: &Value) -> Value {
    workspace_scripts(dir, &json!({ "name": "app", "scripts": scripts }), false)
}

fn app(script: &str) -> Value {
    scripts(Path::new("/work/app"), &json!({ "a": script }))
}

fn assert_pending(refused: &[&str]) {
    for script in refused {
        assert_eq!(app(script)["pending"], json!(["a"]), "{script}");
    }
}

#[test]
fn reads_arrays_brackets_subscripts_and_extended_globs_like_knip() {
    let script = concat!(
        "a=(x $(tsc) y) node a.js; NODE_OPTIONS[0]=\"-r dotenv/config\" vitest; arr+=(\"$s\") eslint *.[jt]s; ",
        "echo @(a|b) $(mocha); [ -f x ] && c8"
    );
    let answer = app(script);
    assert_eq!(answer["pending"], json!([]));
    let expected = [
        "binary:\"node\"",
        "deferResolveEntry:\"a.js\"",
        "binary:\"vitest\"",
        "deferResolve:\"dotenv/config\"",
        "binary:\"eslint\"",
        "binary:\"echo\"",
        "binary:\"c8\"",
        "binary:\"mocha\"",
    ];
    assert_eq!(specifiers(&answer), expected);
    assert_pending(&[
        "a[ 1 ]=x tsc",
        "\"=\"(x) tsc",
        "x=(a\\ b) tsc",
        "x=(# \\\n) tsc",
        "x=($(echo \\a)) tsc",
        "a=(`x`) tsc",
        "a=(x tsc",
        "a=(x)y tsc",
    ]);
}

#[test]
fn reads_arithmetic_and_c_style_for_without_walking_them_like_knip() {
    let script = "X=$((1 + n)) tsx b.ts && ((i++)) && for ((i=0; i<3; i++)); do vite; done; rimraf $(( ${n} * 2 )).js";
    let answer = app(script);
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(
        specifiers(&answer),
        ["binary:\"tsx\"", "deferResolveEntry:\"b.ts\"", "binary:\"rimraf\""]
    );
    let refused = [
        "echo $(( <(x) ))",
        "((a) )",
        "echo ((x))",
        "A=1 ((x))",
        "echo $((\"1\"))",
        "for ((i;\n)); do a; done",
    ];
    assert_pending(&refused);
}

#[test]
fn reads_regular_expression_tests_like_knip() {
    let answer = app("[[ $x =~ ^v([0-9]+)$ ]] && tsc; if [[ \"$a\" =~ (x|y) && -n b ]]; then eslint; fi");
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(specifiers(&answer), ["binary:\"tsc\"", "binary:\"eslint\""]);
    assert_pending(&["[[ a =~ ]] && b", "echo =~ x", "[[ a =~ <(x) ]]", "[[ a =~ (b\nc) ]]"]);
}

#[test]
fn reads_yarn_in_another_folder_of_the_same_workspace_like_knip() {
    let script = "yarn --cwd packages/a build x && yarn --cwd=b run vitest && yarn --cwd c exec tsx d.ts";
    let answer = scripts(Path::new("/work/app"), &json!({ "a": script, "build": "tsc" }));
    assert_eq!(answer["pending"], json!([]));
    let binaries = ["binary:\"tsc\"", "binary:\"vitest\"", "binary:\"tsx\""];
    let expected = [&binaries[..], &["deferResolveEntry:\"d.ts\"", "binary:\"tsc\""]].concat();
    assert_eq!(specifiers(&answer), expected);
    let dirs: Vec<&Value> = answer["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .map(|input| &input["dir"])
        .collect();
    let (packages, b, c) = (
        json!("/work/app/packages/a"),
        json!("/work/app/b"),
        json!("/work/app/c"),
    );
    assert_eq!(dirs, [&packages, &b, &c, &Value::Null, &Value::Null]);
    assert_pending(&["yarn --top-level build", "yarn --cwd a --cwd b build"]);
    let monorepo = json!({ "workspaces": ["packages/*"], "scripts": { "a": "yarn --cwd packages/a build" } });
    assert_eq!(
        workspace_scripts(Path::new("/work/app"), &monorepo, false)["pending"],
        json!(["a"])
    );
}

#[test]
fn reads_bun_files_resolved_on_disk_like_knip() {
    let dir = std::env::temp_dir().join(format!("knip-bun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("dir");
    std::fs::write(dir.join("src/index.ts"), "x").expect("write");
    let script = "bun run src/index.ts && bun src/index && bun run missing.ts && bun scripts/gen.ts && bun build";
    let answer = scripts(&dir, &json!({ "a": script }));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(answer["pending"], json!([]));
    let entry = format!("entry:{}", json!(dir.join("src/index.ts").to_string_lossy()));
    let expected = [
        "binary:\"bun\"",
        &entry,
        "binary:\"bun\"",
        &entry,
        "binary:\"bun\"",
        "binary:\"missing.ts\"",
        "binary:\"bun\"",
        "entry:\"scripts/gen.ts\"",
        "binary:\"bun\"",
    ];
    assert_eq!(specifiers(&answer), expected);
}
