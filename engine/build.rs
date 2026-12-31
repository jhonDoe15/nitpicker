use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const INPUTS: [&str; 7] = [
    "build.rs",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "src",
    "stubs",
    "vendor",
];
const EMBEDDED_FOLDERS: [&str; 5] = [
    "engine/",
    "shared/library-behaviours/",
    "shared/exceptions/engine/",
    "shared/limits/",
    "shared/unused-api/",
];

fn main() {
    let engine = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let engine = engine.canonicalize().expect("the engine folder");
    let repository = engine.parent().expect("the folder of the engine");
    let mut files = BTreeSet::new();
    for input in INPUTS {
        println!("cargo:rerun-if-changed={input}");
        collect(&engine.join(input), &mut files);
    }
    for embedded in files.iter().flat_map(|file| embedded_by(file)).collect::<Vec<_>>() {
        println!("cargo:rerun-if-changed={}", embedded.display());
        files.insert(embedded);
    }
    let mut hash = Sha256::new();
    for file in &files {
        let name = file
            .strip_prefix(repository)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        if !shipped(&name) {
            continue;
        }
        let mut content = std::fs::read(file).expect("an input of the engine");
        content.retain(|byte| *byte != b'\r');
        hash.update(format!("{name}\0{}\0", content.len()));
        hash.update(content);
    }
    println!("cargo:rustc-env=NITPICKER_ENGINE_BUILD_ID={:x}", hash.finalize());
}

fn shipped(name: &str) -> bool {
    EMBEDDED_FOLDERS.iter().any(|folder| name.starts_with(folder)) && !name.split('/').any(|part| part == "fixtures")
}

fn collect(path: &Path, files: &mut BTreeSet<PathBuf>) {
    if path.is_file() {
        files.insert(path.to_path_buf());
    }
    for entry in std::fs::read_dir(path).into_iter().flatten() {
        collect(&entry.expect("an entry of the engine").path(), files);
    }
}

fn embedded_by(source: &Path) -> Vec<PathBuf> {
    if source.extension().is_none_or(|extension| extension != "rs") {
        return Vec::new();
    }
    let text = std::fs::read_to_string(source).expect("a source of the engine");
    let folder = source.parent().expect("the folder of a source");
    ["include_str!(", "include_bytes!("]
        .iter()
        .flat_map(|call| text.split(call).skip(1))
        .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
        .filter_map(|name| folder.join(name).canonicalize().ok())
        .filter(|file| file.is_file())
        .collect()
}
