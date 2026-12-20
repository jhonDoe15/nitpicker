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

fn open_in(server: &Server, project: &str) -> Server {
    let mut call = server.another().expect("a shared compiler");
    call.open(project).expect("project opens");
    call
}

fn latest_project(server: &Server) -> Option<Option<String>> {
    let shared = server.channel.shared()?;
    let (snapshot, project, _) = shared.snapshots.join()?;
    drop(shared.snapshots.leave(snapshot));
    Some(project)
}

#[test]
fn an_idle_compiler_lets_go_of_its_last_project_and_loads_the_next_from_nothing() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-idle-{}", std::process::id()));
    let project = project_with(&folder.join("one"), "export const first = 1;\n");
    let server = Server::start_shared(&compiler, &folder).expect("server");
    let call = open_in(&server, &project);
    assert!(server.joined_if_idle().is_none(), "a call still uses the project");
    drop(call);
    assert_eq!(latest_project(&server), Some(Some(project.clone())));
    server.joined_if_idle().expect("no call uses the project").close_idle().expect("closes");
    assert_eq!(latest_project(&server), Some(None));
    assert!(server.joined_if_idle().is_none(), "nothing is left to close");
    let again = open_in(&server, &project);
    assert_eq!(latest_project(&server), Some(Some(project)));
    drop(again);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_call_that_joins_as_the_project_is_released_keeps_it() {
    let Some(compiler) = installed_compiler() else {
        eprintln!("skipped: no TypeScript 7 compiler installed");
        return;
    };
    let folder = std::env::temp_dir().join(format!("nitpicker-serve-idle-race-{}", std::process::id()));
    let project = project_with(&folder.join("one"), "export const first = 1;\n");
    let server = Server::start_shared(&compiler, &folder).expect("server");
    drop(open_in(&server, &project));
    let mut closing = server.joined_if_idle().expect("idle");
    let mut arriving = server.another().expect("joins");
    closing.close_idle().expect("closes");
    assert_eq!(latest_project(&server), Some(Some(project.clone())), "the arriving call's snapshot stays the latest");
    assert!(arriving.open(&project).is_ok());
    drop((closing, arriving));
    assert_eq!(latest_project(&server), Some(Some(project)));
    let _ = std::fs::remove_dir_all(folder);
}
