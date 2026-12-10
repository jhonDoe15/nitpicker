use super::workspace_scripts;
use serde_json::{Value, json};
use std::path::Path;

fn specifiers(answer: &Value) -> Vec<String> {
    let list = answer["inputs"].as_array().expect("inputs");
    list.iter().map(|input| format!("{}:{}", input["type"].as_str().unwrap_or("?"), input["specifier"])).collect()
}

fn scripts(dir: &Path, scripts: Value) -> Value {
    workspace_scripts(dir, &json!({ "name": "app", "scripts": scripts }), false)
}

#[test]
fn reads_bun_files_resolved_on_disk_like_knip() {
    let dir = std::env::temp_dir().join(format!("knip-bun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("dir");
    std::fs::write(dir.join("src/index.ts"), "x").expect("write");
    let script = "bun run src/index.ts && bun src/index && bun run missing.ts && bun scripts/gen.ts && bun build";
    let answer = scripts(&dir, json!({ "a": script }));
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
