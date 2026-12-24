//! The keys that only union members an object literal is not deprecate, on a fixture project: a `// narrowed:`
//! comment names the key of its line, and no other line has one.
use std::path::{Path, PathBuf};
use std::process::Command;

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

/// `line:column` of every key the comments name.
fn expected(text: &str) -> Vec<String> {
    let marked = text.lines().enumerate().filter_map(|(index, line)| {
        let (code, key) = line.split_once(" // narrowed: ")?;
        let column = code.rfind(key).expect("the key is on its line") + 1;
        Some(format!("{}:{column}", index + 1))
    });
    marked.collect()
}

#[test]
fn names_the_keys_that_only_ruled_out_members_deprecate() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; deprecated keys not compared");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-deprecated-keys");
    let source = root.join("src/keys.ts");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-deprecated-keys-{}.tsv", std::process::id()));
    std::fs::write(&list, format!("{}\tsrc/keys.ts\n", source.display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--format", "legacy", "--rules", "_NarrowedDeprecatedKeys", "--files"])
        .arg(&list)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root.join("tsconfig.json"))
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).expect("json");
    let found: Vec<String> = rows.iter().map(|row| format!("{}:{}", row[2], row[3])).collect();
    assert_eq!(found, expected(&std::fs::read_to_string(&source).expect("fixture")));
}
