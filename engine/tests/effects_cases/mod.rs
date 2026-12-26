//! Compiles Java cases against stubs of the libraries, runs `effects` on the classes and compares the lines it reports
//! with the lines that end in `// reported`.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const REPORTED: &str = "// reported";

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn sources(root: &Path) -> Vec<PathBuf> {
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    let mut found: Vec<PathBuf> = files
        .filter(|file| file.extension().is_some_and(|end| end == "java"))
        .collect();
    found.sort();
    found
}

fn fixtures(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(folder)
}

/// The stubs of the folder, and those of `lost_update` that the folder does not replace.
fn stubs(folder: &str) -> Vec<PathBuf> {
    let own = sources(&fixtures(folder).join("stubs"));
    let class = |file: &Path| file.to_string_lossy().split("/stubs/").last().map(str::to_string);
    let replaced: Vec<_> = own.iter().map(|file| class(file)).collect();
    let shared = sources(&fixtures("lost_update/stubs"))
        .into_iter()
        .filter(|file| !replaced.contains(&class(file)));
    shared.chain(own).collect()
}

/// A folder of cases, and the name of the run, which is its work folder.
pub struct Cases<'a> {
    pub folder: &'a str,
    pub package: &'a str,
    pub name: &'a str,
}

impl Cases<'_> {
    fn sources(&self) -> Vec<PathBuf> {
        sources(&fixtures(self.folder).join("cases").join(self.package))
    }

    pub fn rows(&self, settings: &[(&str, &str)]) -> Vec<Value> {
        timed(
            &work_folder(self.folder, self.name),
            self.folder,
            &self.sources(),
            settings,
        )
        .0
    }

    pub fn marked(&self) -> Vec<(String, u64)> {
        let mut found = Vec::new();
        for source in self.sources() {
            let text = std::fs::read_to_string(&source).expect("case");
            let name = source.file_name().expect("name").to_string_lossy().into_owned();
            let lines = text.lines().zip(1..).filter(|(line, _)| line.ends_with(REPORTED));
            found.extend(lines.map(|(_, at)| (name.clone(), at)));
        }
        found
    }
}

/// The empty work folder of one run.
pub fn work_folder(folder: &str, name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("effects-{folder}"))
        .join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("work folder");
    root
}

/// The rows of every rule on these sources, compiled against the stubs of the folder, and how long the engine took.
pub fn timed(root: &Path, folder: &str, cases: &[PathBuf], settings: &[(&str, &str)]) -> (Vec<Value>, Duration) {
    let (library, classes, resources) = (root.join("stubs"), root.join("cases"), root.join("resources"));
    std::fs::create_dir_all(&resources).expect("work folder");
    run(Command::new("javac")
        .args(["-proc:none", "-d"])
        .arg(&library)
        .args(stubs(folder)));
    run(Command::new("javac")
        .args(["-g", "-proc:none", "-cp"])
        .arg(&library)
        .arg("-d")
        .arg(&classes)
        .args(cases));
    for (file, text) in settings {
        std::fs::write(resources.join(file), text).expect("settings");
    }
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let folders = [("main", &classes), ("classpath", &library), ("resources", &resources)];
    let lines: String = folders
        .iter()
        .map(|(kind, folder)| format!("{kind} {}\n", folder.display()))
        .collect();
    std::fs::write(&input, lines).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    let start = Instant::now();
    run(engine
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let taken = start.elapsed();
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    (report["violations"].as_array().expect("rows").clone(), taken)
}

/// The files and lines of one rule, sorted.
pub fn places(rows: &[Value], rule: &str) -> Vec<(String, u64)> {
    let of_rule = rows.iter().filter(|row| row["rule"] == rule);
    let place = |row: &Value| {
        (
            row["fileName"].as_str().unwrap_or("").to_string(),
            row["line"].as_u64().unwrap_or(0),
        )
    };
    let mut found: Vec<(String, u64)> = of_rule.map(place).collect();
    found.sort();
    found
}
