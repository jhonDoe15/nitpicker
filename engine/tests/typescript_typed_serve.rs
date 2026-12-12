//! The run's shared typed server (`typescript-typed-serve`): calls answered one after another on one compiler
//! server report what separate calls report, and a file changed between calls is read again.
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn compiler() -> Option<PathBuf> {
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
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    let named = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER").map(PathBuf::from);
    named.or_else(|| installed.is_file().then_some(installed))
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn job(compiler: &Path, project: &Path, out: &Path) -> String {
    let args = ["--compiler", &compiler.to_string_lossy(), "--project", &project.to_string_lossy(), "--checks", "public-contracts", "--out", &out.to_string_lossy()];
    serde_json::json!({ "args": args }).to_string()
}

fn methods(out: &Path) -> Vec<String> {
    let report: Value = serde_json::from_str(&std::fs::read_to_string(out).expect("report")).expect("json");
    let rows = report["checks"]["public-contracts"]["findings"].as_array().expect("findings").clone();
    let mut methods: Vec<String> = rows.iter().map(|row| format!("{}.{}", row["contract"].as_str().unwrap(), row["method"].as_str().unwrap())).collect();
    methods.sort();
    methods
}

fn alone(compiler: &Path, project: &Path, out: &Path) -> Vec<String> {
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-typed", "--checks", "public-contracts", "--compiler"])
        .arg(compiler)
        .arg("--project")
        .arg(project)
        .arg("--out")
        .arg(out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    methods(out)
}

#[test]
fn served_calls_match_separate_calls_and_see_changed_files() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; the typed server is not checked");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-serve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-typed");
    copy_folder(&fixtures.join("contracts"), &folder.join("contracts"));
    copy_folder(&fixtures.join("workspace"), &folder.join("workspace"));
    let contracts = folder.join("contracts/tsconfig.json");
    let again = folder.join("contracts/tsconfig.again.json");
    std::fs::copy(&contracts, &again).expect("copy");
    let workspace = folder.join("workspace/tsconfig.json");

    let mut server = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg("typescript-typed-serve").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("server");
    let mut input = server.stdin.take().expect("stdin");
    let mut output = BufReader::new(server.stdout.take().expect("stdout"));
    let mut ask = |project: &Path, name: &str| -> Vec<String> {
        let out = folder.join(name);
        writeln!(input, "{}", job(&compiler, project, &out)).expect("write");
        input.flush().expect("flush");
        let mut line = String::new();
        output.read_line(&mut line).expect("answer");
        let answer: Value = serde_json::from_str(&line).expect("answer json");
        assert_eq!(answer["status"], 0, "{line}");
        methods(&out)
    };

    let first = ask(&contracts, "first.json");
    assert_eq!(first, alone(&compiler, &contracts, &folder.join("alone-first.json")));
    assert!(first.contains(&"Store.remove".to_string()));
    let other = ask(&workspace, "workspace.json");
    assert_eq!(other, alone(&compiler, &workspace, &folder.join("alone-workspace.json")));

    let consumer = folder.join("contracts/src/nested/consumer.ts");
    let text = std::fs::read_to_string(&consumer).expect("consumer");
    std::fs::write(&consumer, format!("{text}store.remove(\"y\");\n")).expect("edit");
    let changed = ask(&again, "changed.json");
    assert!(!changed.contains(&"Store.remove".to_string()), "{changed:?}");
    assert_eq!(changed, alone(&compiler, &again, &folder.join("alone-changed.json")));
    assert_eq!(ask(&contracts, "same-path.json"), changed);

    drop(ask);
    drop(input);
    assert!(server.wait().expect("server ends").success());
    let _ = std::fs::remove_dir_all(&folder);
}
