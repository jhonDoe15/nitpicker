//! The probe of the leftover-work fact on a fixture project: a `// start:` comment names the starts of its line,
//! and no other line has one.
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

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `file:line via [kept]` for every start of the comments.
fn expected(root: &Path, files: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(root.join(file)).expect("fixture");
        for (number, line) in text.lines().enumerate() {
            let Some((_, starts)) = line.split_once("// start: ") else {
                continue;
            };
            let kept = if starts.ends_with(" kept") { " kept" } else { "" };
            let vias = starts.trim_end_matches(" kept").split(' ');
            found.extend(vias.map(|via| format!("{file}:{} {via}{kept}", number + 1)));
        }
    }
    found.sort();
    found
}

/// The probe's rows as `file:line via [kept]`, with or without a listing of test sources.
fn probed(compiler: &Path, root: &Path, files: &[&str], listed_tests: bool) -> Vec<String> {
    let scratch = std::env::temp_dir().join(format!("nitpicker-engine-starts-{listed_tests}-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let sources: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{}", u8::from(file.contains(".test.")), posix(&root.join(file))))
        .collect();
    std::fs::write(
        scratch.join("tests.tsv"),
        format!("{}\n{}\n", posix(root), sources.join("\n")),
    )
    .expect("listing");
    let setting = match listed_tests {
        true => format!("\t_LeftoverWork.tests={}", posix(&scratch.join("tests.tsv"))),
        false => String::new(),
    };
    let listed: Vec<String> = files
        .iter()
        .map(|file| format!("{}\t{file}{setting}", posix(&root.join(file))))
        .collect();
    std::fs::write(scratch.join("files.tsv"), listed.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--format",
            "legacy",
            "--rules",
            "_LeftoverWork",
            "--files",
        ])
        .arg(scratch.join("files.tsv"))
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root.join("tsconfig.json"))
        .current_dir(root)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).expect("json");
    let mut found: Vec<String> = rows
        .iter()
        .map(|row| {
            let message = row[4].as_str().expect("message");
            let via = message.split(['(', ')']).nth(1).unwrap_or(message);
            let kept = if message.contains("keeps a handle") {
                " kept"
            } else {
                ""
            };
            format!("{}:{} {via}{kept}", row[0].as_str().expect("file"), row[2])
        })
        .collect();
    found.sort();
    found
}

#[test]
fn the_probe_reports_the_marked_starts_and_no_others() {
    let Some(compiler) = compiler() else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-starts");
    let root = if cfg!(windows) {
        root
    } else {
        root.canonicalize().expect("root")
    };
    let files = [
        "src/events.test.ts",
        "src/events.ts",
        "src/mailer.ts",
        "src/nest.ts",
        "src/shapes.ts",
        "src/through.ts",
    ];
    for listed_tests in [true, false] {
        assert_eq!(
            probed(&compiler, &root, &files, listed_tests),
            expected(&root, &files),
            "listing: {listed_tests}"
        );
    }
}
