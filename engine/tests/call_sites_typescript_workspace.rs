use serde_json::Value;
use std::process::Command;

#[test]
fn does_not_take_an_unlisted_workspace_package_for_a_library() {
    let work = std::env::temp_dir().join(format!("nitpicker-calls-workspace-{}", std::process::id()));
    std::fs::create_dir_all(work.join("a")).expect("a");
    std::fs::create_dir_all(work.join("b")).expect("b");
    std::fs::write(
        work.join("a/index.ts"),
        "export function greet(loud?: boolean) { return loud; }\ngreet();\ngreet();\n",
    )
    .expect("a source");
    std::fs::write(
        work.join("b/use.ts"),
        "import { greet } from '@x/a';\nexport const said = greet(true);\n",
    )
    .expect("b source");
    std::fs::write(work.join("b/package.json"), r#"{"dependencies":{"@x/a":"*"}}"#).expect("manifest");
    std::fs::write(work.join("a/package.json"), r#"{"name":"@x/a"}"#).expect("a manifest");
    std::fs::write(work.join("files.txt"), "a/index.ts\nb/use.ts").expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "call-sites",
            "--out",
            "out.json",
            "--project",
            ".",
            "--files",
            "files.txt",
        ])
        .current_dir(&work)
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(work.join("out.json")).expect("report");
    let report: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["needlessParameters"].as_array().map(Vec::len), Some(0));
    std::fs::remove_dir_all(&work).expect("cleanup");
}
