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
    assert!(answers[0].stderr.starts_with("unknown check nothing"));
}

#[test]
fn an_idle_line_gets_no_answer() {
    let input = [r#"{"idle": true}"#, r#"{"args": ["--compiler", "tsc", "--project", "p.json", "--checks", "nothing", "--out", "o"]}"#, r#"{"idle": true}"#].join("\n");
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("unknown check nothing"));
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
