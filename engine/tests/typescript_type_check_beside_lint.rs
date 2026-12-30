//! The type check that `typescript-lint` runs on its own compilers, against the one of the typed server.
mod lint_rows;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const RULES: &str = r#"type-aware=[{"name":"no-floating-promises"},{"name":"await-thenable"}]"#;
const TOLD: [&str; 6] = [
    "--rules",
    "_TypeAware",
    "--files",
    "files.tsv",
    "--settings",
    "settings.txt",
];
const APART: &str = "opens a program of its own";
const ERRORS: &str = "export const total: number = 'text';\nasync function load() {}\nload();\nmissing();\n";

fn linked() -> Option<PathBuf> {
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return None;
    }
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules");
    Some(modules.join("@tsrs/linux-x64-gnu/tsrs")).filter(|file| file.is_file())
}

/// A project whose lint config takes `src` and whose check config takes `src` and `extra`.
struct Fixture {
    root: PathBuf,
    compiler: PathBuf,
    linted: Vec<String>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Fixture {
    fn of(name: &str, files: &[(&str, &str)]) -> Option<Fixture> {
        let root = std::env::temp_dir().join(format!("nitpicker-check-beside-{}-{name}", std::process::id()));
        let mut fixture = Fixture {
            root,
            compiler: linked()?,
            linted: Vec::new(),
        };
        fixture.options("lint.json", &json!({}), &["src"]);
        fixture.options("check.json", &json!({}), &["src", "extra"]);
        for (file, text) in files {
            fixture.write(file, text);
            if file.starts_with("src/") {
                fixture.linted.push((*file).to_string());
            }
        }
        Some(fixture)
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    fn options(&self, config: &str, added: &Value, include: &[&str]) {
        let mut options = json!({
            "target": "es2022", "module": "esnext", "moduleResolution": "bundler",
            "strict": true, "types": [], "noEmit": true,
        });
        let known = options.as_object_mut().expect("options");
        known.extend(added.as_object().expect("options").clone());
        let text = json!({ "compilerOptions": options, "include": include });
        self.write(config, &text.to_string());
    }

    fn job(&self, more: &[&str]) -> String {
        let (compiler, project) = (self.compiler.display(), self.root.join("check.json"));
        let mut args = vec![json!("--compiler"), json!(compiler.to_string())];
        args.extend([
            json!("--project"),
            json!(project),
            json!("--reported"),
            json!(self.root),
        ]);
        args.extend(more.iter().map(|value| json!(value)));
        json!({ "command": "typescript-typecheck", "args": args }).to_string()
    }

    fn alone(&self, job: &str) -> Value {
        let mut server = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .arg("typescript-typed-serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("server");
        let mut input = server.stdin.take().expect("stdin");
        writeln!(input, "{job}").expect("job");
        drop(input);
        answer(&server.wait_with_output().expect("answer").stdout)
    }

    fn listed(&self) {
        let row = |name: &String| format!("{}\t{name}\t#1\n", self.root.join(name).display());
        self.write("files.tsv", &self.linted.iter().map(row).collect::<String>());
        self.write("settings.txt", &format!("unread=1\n{RULES}\n"));
    }

    fn engine(&self, sessions: usize) -> Command {
        let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
        engine
            .current_dir(&self.root)
            .args(["typescript-lint", "--typed-sessions", &sessions.to_string()])
            .arg("--compiler")
            .arg(&self.compiler)
            .arg("--project")
            .arg(self.root.join("lint.json"));
        engine
    }

    fn lint(&self, sessions: usize, more: &[&str]) -> Output {
        self.listed();
        let output = self
            .engine(sessions)
            .args(TOLD)
            .args(more)
            .output()
            .expect("engine runs");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        output
    }

    /// Starts the lint, waits until it has answered the type check, and only then says what to lint.
    fn told_later(&self, sessions: usize, told: &str) -> Output {
        let answered = self.root.join("later.json");
        let _ = std::fs::remove_file(&answered);
        let mut engine = self
            .engine(sessions)
            .args([
                "--type-check",
                "job.json",
                "--type-check-out",
                "later.json",
                "--rest-on-stdin",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("engine");
        let deadline = Instant::now() + Duration::from_secs(120);
        while std::fs::read(&answered).map_or(true, |answer| answer.is_empty()) {
            assert!(Instant::now() < deadline, "no answer to the type check");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut input = engine.stdin.take().expect("stdin");
        input.write_all(told.as_bytes()).expect("told");
        drop(input);
        engine.wait_with_output().expect("engine runs")
    }

    /// Checks beside the lint, asserts that both answers are what each gives alone, and returns the check's findings
    /// with what the engine said about it.
    fn beside(&self, sessions: usize, flags: &[&str]) -> (Value, String) {
        let job = self.job(&[]);
        self.write("job.json", &job);
        let asked = ["--type-check", "job.json", "--type-check-out", "answer.json"];
        let output = self.lint(sessions, &[&asked, flags].concat());
        let found = answer(&std::fs::read(self.root.join("answer.json")).expect("answer"));
        assert_eq!(found, self.alone(&job));
        assert_eq!(
            lint_rows::rows(&output.stdout),
            lint_rows::rows(&self.lint(sessions, flags).stdout)
        );
        (found, String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

fn answer(text: &[u8]) -> Value {
    let mut answer: Value = serde_json::from_slice(text).expect("json");
    assert_eq!(answer["status"], 0, "{answer}");
    answer["findings"].take()
}

fn codes(findings: &Value) -> Vec<i64> {
    let all = findings["diagnostics"].as_array().expect("diagnostics");
    all.iter()
        .filter_map(|diagnostic| diagnostic["code"].as_i64())
        .collect()
}

#[test]
fn checks_the_lint_program_and_the_files_only_the_check_holds() {
    let files = [
        ("src/a.ts", ERRORS),
        (
            "extra/b.ts",
            "import { total } from '../src/a';\nexport const text: string = total;\n",
        ),
        (
            "extra/unused.d.ts",
            "declare module 'nobody-imports-this' {\n  export const a: number;\n}\n",
        ),
    ];
    let Some(fixture) = Fixture::of("alike", &files) else {
        return;
    };
    let (found, told) = fixture.beside(1, &[]);
    assert!(!told.contains(APART), "{told}");
    assert_eq!(codes(&found), [2322, 2304, 2322]);
}

#[test]
fn gives_the_same_answer_from_several_compilers() {
    let Some(mut fixture) = Fixture::of("sessions", &[("extra/b.ts", "export const b: number = 'b';\n")]) else {
        return;
    };
    for index in 0..100 {
        let name = format!("src/file{index:03}.ts");
        fixture.write(&name, ERRORS);
        fixture.linted.push(name);
    }
    let (found, told) = fixture.beside(3, &[]);
    assert!(!told.contains(APART), "{told}");
    assert_eq!(codes(&found).len(), 201);
}

#[test]
fn lists_the_errors_in_the_order_of_the_check_program() {
    let Some(mut fixture) = Fixture::of("order", &[("extra/b.ts", "export const b: number = 'b';\n")]) else {
        return;
    };
    fixture.options("check.json", &json!({}), &["extra", "src"]);
    for index in 0..70 {
        let name = format!("src/file{index:02}.ts");
        fixture.write(&name, ERRORS);
        fixture.linted.push(name);
    }
    let (found, told) = fixture.beside(3, &[]);
    assert!(!told.contains(APART), "{told}");
    let files: Vec<&str> = found["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter_map(|diagnostic| diagnostic["fileName"].as_str())
        .collect();
    assert!(files[0].ends_with("extra/b.ts") && files[1..].is_sorted(), "{files:?}");
    assert_eq!(codes(&found)[..5], [2322, 2322, 2304, 2322, 2304]);
}

#[test]
fn checks_no_file_that_a_narrower_config_leaves_out() {
    let files = [("src/a.ts", ERRORS), ("extra/b.ts", "export const b: number = 'b';\n")];
    let Some(fixture) = Fixture::of("scoped", &files) else {
        return;
    };
    let job = fixture.job(&["--scoped", fixture.root.join("lint.json").to_str().expect("path")]);
    fixture.write("job.json", &job);
    let output = fixture.lint(1, &["--type-check", "job.json", "--type-check-out", "answer.json"]);
    let beside = answer(&std::fs::read(fixture.root.join("answer.json")).expect("answer"));
    let alone = fixture.alone(&job);
    assert!(!String::from_utf8_lossy(&output.stderr).contains(APART));
    assert_eq!(
        (codes(&beside), codes(&alone)),
        (vec![2322, 2304], vec![2322, 2304, 2322])
    );
    assert_eq!(beside["files"], alone["files"]);
}

#[test]
fn includes_the_errors_of_declarations() {
    let class = "export const Hidden = class {\n  private secret = 1;\n};\n";
    let Some(fixture) = Fixture::of("declarations", &[("src/a.ts", class), ("extra/b.ts", class)]) else {
        return;
    };
    let declares = json!({ "declaration": true });
    fixture.options("lint.json", &declares, &["src"]);
    fixture.options("check.json", &declares, &["src", "extra"]);
    let (found, told) = fixture.beside(1, &[]);
    assert!(!told.contains(APART), "{told}");
    assert_eq!(codes(&found), [4094, 4094]);
}

#[test]
fn opens_a_program_of_its_own_when_an_added_file_reaches_the_others() {
    let uses =
        "import { a } from 'somewhere';\nimport style from './a.css';\nexport const b: string = shared + a + style;\n";
    let cases = [
        (
            "globals",
            "extra/b.d.ts",
            "declare const shared: string;\n",
            "declares globals",
        ),
        (
            "module",
            "extra/b.d.ts",
            "declare module 'somewhere' {\n  export const a: string;\n}\n",
            "declares globals",
        ),
        (
            "pattern",
            "extra/b.d.ts",
            "declare module '*.css' {\n  const text: string;\n  export default text;\n}\n",
            "by a pattern",
        ),
        (
            "augments",
            "extra/b.ts",
            "declare global {\n  const shared: string;\n}\nexport {};\n",
            "augments",
        ),
        (
            "names",
            "extra/b.d.ts",
            "export const a: string;\nexport as namespace shared;\n",
            "exports a global name",
        ),
    ];
    for (name, file, text, reason) in cases {
        let Some(fixture) = Fixture::of(name, &[("src/a.ts", uses), (file, text)]) else {
            return;
        };
        let (_, told) = fixture.beside(1, &[]);
        assert!(told.contains(APART) && told.contains(reason), "{name}: {told}");
    }
}

#[test]
fn opens_a_program_of_its_own_for_other_options_or_files() {
    let Some(fixture) = Fixture::of("options", &[("src/a.ts", "export const a = (b) => b;\n")]) else {
        return;
    };
    fixture.options("check.json", &json!({ "noImplicitAny": false }), &["src"]);
    let (found, told) = fixture.beside(1, &[]);
    assert!(told.contains("compiler options differ"), "{told}");
    assert_eq!(codes(&found), Vec::<i64>::new());

    fixture.write("src/c.ts", "export const c = 1;\n");
    let only = json!({ "files": ["src/a.ts"], "compilerOptions": { "strict": true, "types": [], "noEmit": true } });
    fixture.write("check.json", &only.to_string());
    let both = json!({ "files": ["src/a.ts", "src/c.ts"], "compilerOptions": only["compilerOptions"] });
    fixture.write("lint.json", &both.to_string());
    let (_, told) = fixture.beside(1, &[]);
    assert!(told.contains("lacks files of the lint project"), "{told}");
}

#[test]
fn answers_without_a_file_to_lint() {
    let Some(mut fixture) = Fixture::of("empty", &[("src/a.ts", ERRORS)]) else {
        return;
    };
    fixture.linted.clear();
    let (found, told) = fixture.beside(1, &[]);
    assert!(!told.contains(APART), "{told}");
    assert_eq!(codes(&found), [2322, 2304]);
}

#[test]
fn answers_when_the_lint_asks_the_compilers_of_a_server() {
    let Some(fixture) = Fixture::of("server", &[("src/a.ts", ERRORS)]) else {
        return;
    };
    let (found, told) = fixture.beside(1, &["--server", "no-server.sock"]);
    assert!(told.contains(APART), "{told}");
    assert_eq!(codes(&found), [2322, 2304]);
}

#[test]
fn opens_and_checks_the_project_before_it_is_told_what_to_lint() {
    let files = [
        ("src/a.ts", ERRORS),
        ("src/c.ts", ERRORS),
        ("extra/b.ts", "export const b: number = 'b';\n"),
    ];
    let Some(fixture) = Fixture::of("told-later", &files) else {
        return;
    };
    let job = fixture.job(&[]);
    fixture.write("job.json", &job);
    let listed = lint_rows::rows(&fixture.lint(1, &[]).stdout);
    let checked = fixture.alone(&job);
    for sessions in [1, 2] {
        let output = fixture.told_later(sessions, &TOLD.join("\n"));
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(lint_rows::rows(&output.stdout), listed);
        assert_eq!(
            answer(&std::fs::read(fixture.root.join("later.json")).expect("answer")),
            checked
        );
    }
    let nothing = fixture.told_later(1, "");
    assert!(nothing.status.success() && nothing.stdout.is_empty());
    let project = fixture.told_later(1, "--project\nother.json");
    assert!(String::from_utf8_lossy(&project.stderr).contains("go before --rest-on-stdin"));
}

#[test]
fn answers_questions_about_the_findings_on_the_program_it_linted() {
    let text = "export const load: () => Promise<number> = async () => 1;\nexport const loose = async () => 1;\n";
    let Some(fixture) = Fixture::of("questions", &[("src/a.ts", text)]) else {
        return;
    };
    fixture.listed();
    fixture.write("job.json", &fixture.job(&[]));
    let question = |start: usize| {
        let end = start + "async () => 1".len();
        json!({ "file": fixture.root.join("src/a.ts"), "start": start, "end": end, "ask": "promise-context" })
    };
    let places: Vec<Value> = text.match_indices("async").map(|(start, _)| question(start)).collect();
    let asked = json!({ "questions": places });
    let told = [&TOLD, &["--out", "rows.json", "--told"][..]].concat().join("\n");
    let output = fixture.told_later(2, &format!("{told}\n{asked}\n{asked}\n"));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let answers = json!({ "answers": [true, false] });
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("written\n{answers}\n{answers}\n")
    );
    assert!(fixture.root.join("rows.json").is_file());
}
