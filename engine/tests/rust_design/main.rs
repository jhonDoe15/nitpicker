use std::fmt::Write as _;

mod conditions;
mod steps;

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

const MANIFEST: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";

fn report(name: &str, files: &[(&str, &str)]) -> Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-rust-design-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut listed = String::new();
    for (file, text) in files.iter().chain(&[("Cargo.toml", MANIFEST)]) {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(&path, text).expect("fixture");
        if file.ends_with(".rs") {
            let _ = writeln!(listed, "{}\t{file}", path.display());
        }
    }
    let (list, out) = (root.join("list.txt"), root.join("out.json"));
    std::fs::write(&list, listed).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["rust", "--rules", "", "--depth", "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    report
}
