//! Runs the rules that learn a convention from the whole program on fixture projects, one compiler program per
//! subproject (its own `tsconfig.json`), and compares with what the ESLint version of the rules reported for the same
//! files with the JavaScript compiler. Every file of a subproject feeds the rule's index; the files named `case-` are
//! linted. A `libraries` folder of a subproject becomes its `node_modules`.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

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

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("read folder").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn cases(folder: &Path, relative: &str, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder).expect("read folder").flatten() {
        let name = format!("{relative}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            cases(&entry.path(), &name, found);
        } else if name.rsplit('/').next().is_some_and(|file| file.starts_with("case-")) {
            found.push(name);
        }
    }
}

fn lint(rule: &str, root: &Path, subproject: &str, compiler: &Path) -> Vec<Row> {
    let mut files = Vec::new();
    cases(
        &root.join(subproject).join("src"),
        &format!("{subproject}/src"),
        &mut files,
    );
    files.sort();
    let list = root.join(format!("{subproject}.tsv"));
    let out = root.join(format!("{subproject}.json"));
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}", root.join(file).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", rule, "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root.join(subproject).join("tsconfig.json"))
        .current_dir(root)
        .status()
        .expect("engine runs");
    assert!(status.success());
    lint_rows::rows(std::fs::read_to_string(&out).expect("rows"))
}

fn compare(name: &str, rule: &str) {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; {name} not compared");
        return;
    };
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
        .join("project");
    let root = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_tree(&fixture, &root);
    let root = if cfg!(windows) {
        root
    } else {
        root.canonicalize().expect("root")
    };
    let mut subprojects: Vec<String> = std::fs::read_dir(&root)
        .expect("read folder")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    subprojects.sort();
    for subproject in &subprojects {
        let libraries = root.join(subproject).join("libraries");
        if libraries.is_dir() {
            std::fs::rename(&libraries, root.join(subproject).join("node_modules")).expect("libraries");
        }
    }
    let mut rows: Vec<Row> = subprojects
        .iter()
        .flat_map(|subproject| lint(rule, &root, subproject, &compiler))
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/expected/{name}.json"));
    let mut expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected).expect("expected")).expect("json");
    expected.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    assert_eq!(rows, expected);
}

#[test]
fn unscoped_record_access_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-record-scope", "no-unscoped-record-access");
}

#[test]
fn unguarded_deleted_items_matches_the_plugin_on_the_fixture_projects() {
    compare("typescript-typed-deleted-items", "no-unguarded-deleted-items");
}

#[test]
fn optional_orm_filter_matches_the_plugin_on_the_fixture_projects() {
    compare("typescript-typed-optional-filters", "no-optional-orm-filter");
}
