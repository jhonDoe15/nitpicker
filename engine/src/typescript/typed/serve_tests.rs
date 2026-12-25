use super::*;

fn args(text: &[&str]) -> Vec<String> {
    text.iter().map(|arg| arg.to_string()).collect()
}

#[test]
fn reads_every_argument_of_a_call() {
    let request = parse(&args(&["--compiler", "tsc", "--project", "p/tsconfig.json", "--checks", "design,unused-api", "--input", "design=d.json", "--all-reads", "--out", "o.json", "--server", "/tmp/s"])).unwrap();
    assert_eq!(request.compiler, Some(PathBuf::from("tsc")));
    assert_eq!(request.project.as_deref(), Some("p/tsconfig.json"));
    assert_eq!(request.checks, ["design", "unused-api"]);
    assert_eq!(request.options.inputs.get("design").map(String::as_str), Some("d.json"));
    assert!(request.options.all_reads);
    assert_eq!(request.out.as_deref(), Some("o.json"));
    assert_eq!(request.server.as_deref(), Some("/tmp/s"));
}

#[test]
fn refuses_unknown_and_unfinished_arguments() {
    assert_eq!(parse(&args(&["--fast"])).err().as_deref(), Some("unknown argument --fast"));
    assert_eq!(parse(&args(&["--project"])).err().as_deref(), Some("--project needs a value"));
    assert!(parse(&args(&["--input", "design"])).is_err());
}

#[test]
fn hands_on_absolute_paths_without_the_server() {
    let request = parse(&args(&["--compiler", "tsc", "--project", "p/tsconfig.json", "--checks", "design", "--input", "design=d.json", "--out", "o.json", "--server", "/tmp/s"])).unwrap();
    let forwarded = forwarded_args(&request);
    let again = parse(&forwarded).unwrap();
    assert!(again.server.is_none());
    assert_eq!(again.checks, ["design"]);
    for path in [again.compiler.unwrap().to_string_lossy().to_string(), again.project.unwrap(), again.out.unwrap(), again.options.inputs["design"].clone()] {
        assert!(Path::new(&path).is_absolute(), "{path}");
    }
}

#[test]
fn answers_each_line_and_refuses_what_it_cannot_serve() {
    let input = [
        r#"{"args": ["--compiler", "tsc", "--project", "p.json", "--checks", "nothing", "--out", "o.json"]}"#,
        r#"{"args": ["--compiler", "tsc", "--project", "p.json", "--checks", "design"]}"#,
        r#"{"args": ["--compiler", "tsc", "--project", "p.json", "--checks", "design", "--out", "o", "--server", "s"]}"#,
        "not json",
    ]
    .join("\n");
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).unwrap();
    let answers: Vec<Answer> = String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 4);
    assert!(answers.iter().all(|answer| answer.status == BAD_REQUEST), "{answers:?}");
    assert!(answers.iter().any(|answer| answer.stderr.starts_with("unknown check nothing")), "{answers:?}");
}

#[test]
fn a_missing_compiler_means_types_unavailable() {
    let request = parse(&args(&["--compiler", "/nonexistent/tsc", "--project", "p.json", "--checks", "design", "--out", "o.json"])).unwrap();
    let mut kept = None;
    let answer = answer(&request, &mut kept);
    assert_eq!(answer.status, TYPES_UNAVAILABLE);
    assert!(kept.is_none());
}

struct Pipe {
    written: Vec<u8>,
    reply: std::io::Cursor<Vec<u8>>,
}

impl Read for Pipe {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.reply.read(buffer)
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.written.write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_forwarded_call_reads_one_answer_and_fails_on_none() {
    let pipe = Pipe { written: Vec::new(), reply: std::io::Cursor::new(b"{\"status\":3,\"stderr\":\"no\"}\n".to_vec()) };
    let answer = exchange(pipe, "{}").unwrap();
    assert_eq!((answer.status, answer.stderr.as_str()), (3, "no"));
    let silent = Pipe { written: Vec::new(), reply: std::io::Cursor::new(Vec::new()) };
    assert!(exchange(silent, "{}").is_err());
}

#[test]
fn a_call_runs_alone_when_nothing_listens() {
    assert!(connect("/nonexistent/nitpicker-typed-server").is_err());
}

fn installed_compiler() -> Option<PathBuf> {
    let named = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER").map(PathBuf::from);
    let package = "../node_modules/@typescript/typescript-linux-x64";
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join(package).join("lib/tsc");
    named.or(Some(installed)).filter(|path| path.is_file())
}

fn project_with(folder: &Path, source: &str) -> String {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("a.ts"), source).unwrap();
    let config = r#"{"compilerOptions":{"strict":true,"noEmit":true},"files":["a.ts"]}"#;
    std::fs::write(folder.join("tsconfig.json"), config).unwrap();
    folder.join("tsconfig.json").to_string_lossy().to_string()
}

fn remembered(server: &Server) -> usize {
    server.references.remembered()
}

#[test]
fn the_server_forgets_the_symbols_of_the_project_before() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-forget-{}", std::process::id()));
    let mut kept = None;
    for (name, source) in [("one", "export const first = 1;\n"), ("two", "export const second = 2;\n")] {
        let project = project_with(&folder.join(name), source);
        let mut session = session_for(&compiler, &project, &mut kept).expect("types");
        assert_eq!(remembered(&session.server), 0, "{name}: loading forgets the project before");
        let file = session.files.iter().find(|file| file.ends_with("/a.ts")).cloned().expect("a.ts");
        let found = session.server.symbols_at_positions(&session.project, &file, &[13]).expect("symbols");
        assert!(found[0].is_some(), "{name}");
        assert!(remembered(&session.server) > 0);
        let version = session.version.clone();
        kept = Some(Kept { compiler: compiler.clone(), version, server: session.into_server() });
    }
    let session = session_for(&compiler, &project_with(&folder.join("one"), "export const first = 1;\n"), &mut kept);
    let session = session.expect("types");
    assert_eq!(remembered(&Kept::of(&compiler, session).server), 0, "a kept server holds no symbols");
    let _ = std::fs::remove_dir_all(folder);
}

/// How many files the program holds that the server opens for these checks of a package with one importing file.
fn opened_files(compiler: &Path, folder: &Path, checks: &str) -> u64 {
    let path = |file: &str| folder.join(file).to_string_lossy().to_string();
    let written = |file: &str, value: serde_json::Value| std::fs::write(folder.join(file), value.to_string()).unwrap();
    project_with(&folder.join("own"), "export const first = 1;\n");
    project_with(&folder.join("other"), "import { first } from '../own/a';\nexport const second = first;\n");
    written("input.json", serde_json::json!({ "react": false, "files": {} }));
    written("tsconfig.json", serde_json::json!({ "extends": path("own/tsconfig.json"), "files": [path("own/a.ts"), path("other/a.ts")] }));
    let (config, out, inputs) = (path("tsconfig.json"), path("out.json"), path("input.json"));
    let inputs = checks.split(',').map(|check| format!("{check}={inputs}")).collect::<Vec<_>>();
    let mut words = vec!["--compiler", compiler.to_str().unwrap(), "--project", &config, "--checks", checks, "--out", &out];
    words.extend(inputs.iter().flat_map(|input| ["--input", input.as_str()]));
    let answer = answer(&parse(&args(&words)).unwrap(), &mut None);
    assert_eq!(answer.status, 0, "{}", answer.stderr);
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    report["session"]["program_files"].as_u64().expect("program_files")
}

#[test]
fn a_served_call_leaves_out_the_files_that_change_no_answer() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-narrow-{}", std::process::id()));
    let narrowed = opened_files(&compiler, &folder, "unused-api");
    let whole = opened_files(&compiler, &folder, "public-contracts");
    assert_eq!(narrowed + 1, whole, "only the importing file is left out");
    let _ = std::fs::remove_dir_all(folder);
}

fn kept_compiler(compiler: &Path, folder: &Path) -> Kept {
    let mut kept = None;
    let session = session_for(compiler, &project_with(folder, "export const first = 1;\n"), &mut kept).expect("types");
    Kept::of(compiler, session)
}

#[test]
fn one_usable_compiler_stays_idle_and_lets_go_of_its_project() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-pool-{}", std::process::id()));
    let idle = std::sync::Mutex::new(None);
    let mut unfit = kept_compiler(&compiler, &folder.join("unfit"));
    unfit.server.channel.mark_broken();
    assert!(threads::keep(&idle, Some(unfit)).is_some(), "an unfit compiler is stopped");
    assert!(threads::keep(&idle, Some(kept_compiler(&compiler, &folder.join("one")))).is_none());
    assert!(threads::keep(&idle, Some(kept_compiler(&compiler, &folder.join("two")))).is_some(), "one stays idle");
    threads::release_idle(&idle);
    threads::release_idle(&idle);
    let mut kept = idle.lock().expect("idle").take();
    assert!(kept.as_mut().is_some_and(|kept| kept.server.channel.is_usable()));
    let again = project_with(&folder.join("one"), "export const first = 1;\n");
    assert!(session_for(&compiler, &again, &mut kept).is_ok());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_reused_compiler_sees_files_created_and_changed_since_it_loaded_a_project() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-new-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("app")).unwrap();
    std::fs::create_dir_all(folder.join("shared/empty")).unwrap();
    std::fs::write(folder.join("shared/a.ts"), "export const a = 1;\n").unwrap();
    std::fs::write(folder.join("shared/old.ts"), "export const old = 1;\n").unwrap();
    let config = r#"{"compilerOptions":{"strict":true,"noEmit":true},"include":["../shared"]}"#;
    std::fs::write(folder.join("app/tsconfig.json"), config).unwrap();
    let project = folder.join("app/tsconfig.json").to_string_lossy().to_string();
    let mut kept = None;
    let session = session_for(&compiler, &project, &mut kept).expect("types");
    kept = Some(Kept::of(&compiler, session));
    std::fs::create_dir_all(folder.join("shared/later")).unwrap();
    for added in ["shared/empty/b.ts", "shared/later/c.ts"] {
        std::fs::write(folder.join(added), "export const added = 1;\n").unwrap();
    }
    std::fs::write(folder.join("shared/a.ts"), "export const renamed = 1;\n").unwrap();
    std::fs::rename(folder.join("shared/old.ts"), folder.join("shared/new.ts")).unwrap();
    let mut session = session_for(&compiler, &project, &mut kept).expect("types");
    assert!(!session.files.iter().any(|file| file.ends_with("/shared/old.ts")), "{:?}", session.files);
    for added in ["/shared/empty/b.ts", "/shared/later/c.ts", "/shared/new.ts"] {
        assert!(session.files.iter().any(|file| file.ends_with(added)), "{added}: {:?}", session.files);
    }
    let changed = session.files.iter().find(|file| file.ends_with("/shared/a.ts")).cloned().expect("a.ts");
    let found = session.server.symbols_at_positions(&session.project, &changed, &[13]).expect("symbols");
    assert_eq!(found[0].as_ref().map(|symbol| symbol.name.as_str()), Some("renamed"));
    let _ = std::fs::remove_dir_all(folder);
}
