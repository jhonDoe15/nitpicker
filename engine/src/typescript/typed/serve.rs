//! One compiler server for the typed checks of many projects. A run starts `typescript-typed-serve` once and
//! writes each call's arguments to its input, one JSON line per call; the server stays up between calls, so a
//! file that several projects' programs hold is parsed once. A call started with `--server <address>` hands
//! its arguments to the run that listens there and waits for the answer; when nothing listens, it runs alone.
use super::Options;
use crate::typescript::types::compiler;
use crate::typescript::types::server::Server;
use crate::typescript::types::session::Session;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// Exit status of a call when the compiler's types are not available: the binary is missing, its version is
/// not supported, or the server failed. The caller runs its own check instead.
pub const TYPES_UNAVAILABLE: i32 = 3;
pub const BAD_REQUEST: i32 = 2;
const STOPPED: i32 = 101;

/// The arguments of one `typescript-typed` call.
#[derive(Default)]
pub struct Request {
    pub compiler: Option<PathBuf>,
    pub project: Option<String>,
    pub out: Option<String>,
    pub checks: Vec<String>,
    pub options: Options,
    /// Where the run's shared server listens.
    pub server: Option<String>,
}

/// How a call ended: its exit status and what it writes to standard error.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Answer {
    pub status: i32,
    pub stderr: String,
    /// The report, when the call named no file to write it to.
    #[serde(skip)]
    pub report: Option<String>,
    /// What a served call other than `typescript-typed` sends back: the typed rules' findings of a `typescript-lint`
    /// call, the diagnostics of a `typescript-typecheck` call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<serde_json::Value>,
    /// The number of the job it answers, when the run's server gave the job one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
}

impl Answer {
    pub fn failed(status: i32, stderr: String) -> Answer {
        Answer { status, stderr, report: None, findings: None, id: None }
    }
}

#[derive(Deserialize)]
struct Job {
    #[serde(default)]
    id: Option<u64>,
    args: Vec<String>,
    /// `typescript-lint` for the typed rules of a lint call, `typescript-typecheck` for a type check; a
    /// `typescript-typed` call names none.
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    files: Vec<crate::typescript::rules::typed::served::ServedFile>,
    /// The distinct settings lists the files of a lint call name by index.
    #[serde(default)]
    settings: Vec<Vec<String>>,
}

/// The server that answered the last call, kept for the next one.
pub struct Kept {
    compiler: PathBuf,
    version: String,
    server: Server,
}

impl Kept {
    /// A server that answered a call without a session, for the next call.
    pub(crate) fn new(compiler: &Path, version: String, server: Server) -> Kept {
        Kept { compiler: compiler.to_path_buf(), version, server }
    }

    /// The server of a session that is done, for the next call, without the symbols of the session's project.
    pub fn of(compiler: &Path, session: Session) -> Kept {
        let version = session.version.clone();
        let mut server = session.into_server();
        server.references.forget();
        Kept { compiler: compiler.to_path_buf(), version, server }
    }

    /// A server for one more call on the same compiler, when the compiler answers several calls at once.
    fn another(&self) -> Option<Kept> {
        Some(Kept { compiler: self.compiler.clone(), version: self.version.clone(), server: self.server.another()? })
    }

    /// The server with no snapshot of a call left in use, to hand out servers for later calls.
    fn idle(mut self) -> Kept {
        self.server.leave();
        self
    }
}

thread_local! {
    /// Whether a new compiler on this thread is to answer several calls at once: true on the threads of `serve`.
    static SHARING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn parse(args: &[String]) -> Result<Request, String> {
    let mut request = Request::default();
    let mut values = args.iter();
    while let Some(name) = values.next() {
        let mut value = || values.next().cloned().ok_or_else(|| format!("{name} needs a value"));
        match name.as_str() {
            "--compiler" => request.compiler = Some(PathBuf::from(value()?)),
            "--project" => request.project = Some(value()?),
            "--checks" => request.checks = value()?.split(',').filter(|check| !check.is_empty()).map(String::from).collect(),
            "--out" => request.out = Some(value()?),
            "--server" => request.server = Some(value()?),
            "--all-reads" => request.options.all_reads = true,
            "--input" => {
                let pair = value()?;
                let (check, file) = pair.split_once('=').ok_or("--input <check>=<file>")?;
                request.options.inputs.insert(check.to_string(), file.to_string());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(request)
}

fn absolute(path: &str) -> String {
    std::path::absolute(path).ok().and_then(|path| path.to_str().map(String::from)).unwrap_or_else(|| path.to_string())
}

/// The arguments again, with every path absolute so that a process in another folder reads the same files.
fn forwarded_args(request: &Request) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(compiler) = &request.compiler {
        args.extend(["--compiler".to_string(), absolute(&compiler.to_string_lossy())]);
    }
    if let Some(project) = &request.project {
        args.extend(["--project".to_string(), absolute(project)]);
    }
    args.extend(["--checks".to_string(), request.checks.join(",")]);
    let mut inputs: Vec<(&String, &String)> = request.options.inputs.iter().collect();
    inputs.sort();
    for (check, file) in inputs {
        args.extend(["--input".to_string(), format!("{check}={}", absolute(file))]);
    }
    if request.options.all_reads {
        args.push("--all-reads".to_string());
    }
    if let Some(out) = &request.out {
        args.extend(["--out".to_string(), absolute(out)]);
    }
    args
}

/// Runs the call on the kept server when it is for the same compiler and still usable, else on a new one.
/// The server is kept again afterwards whatever the checks found.
pub fn answer(request: &Request, kept: &mut Option<Kept>) -> Answer {
    let started = Instant::now();
    if let Some(unknown) = request.checks.iter().find(|name| !super::CHECKS.contains(&name.as_str())) {
        return Answer::failed(BAD_REQUEST, format!("unknown check {unknown}; known: {}", super::CHECKS.join(", ")));
    }
    let (Some(compiler), Some(project)) = (&request.compiler, &request.project) else {
        return Answer::failed(BAD_REQUEST, "typescript-typed needs --compiler and --project".to_string());
    };
    let report = session_for(compiler, project, kept).and_then(|mut session| {
        let report = super::run_on(&mut session, project, &request.checks, &request.options);
        *kept = Some(Kept::of(compiler, session));
        report
    });
    let report = match report {
        Ok(report) => report,
        Err(error) => return Answer::failed(TYPES_UNAVAILABLE, format!("types unavailable: {error}")),
    };
    let stderr = format!("{} checks; {:.0} ms; {}", request.checks.len(), started.elapsed().as_secs_f64() * 1e3, report["session"]);
    match &request.out {
        None => Answer { status: 0, stderr, report: Some(report.to_string()), findings: None, id: None },
        Some(out) => match std::fs::write(out, report.to_string()) {
            Ok(()) => Answer { status: 0, stderr, report: None, findings: None, id: None },
            Err(error) => Answer::failed(STOPPED, format!("cannot write {out}: {error}")),
        },
    }
}

/// The kept server when it is for the same compiler and still usable, else a new one started in the tsconfig's folder,
/// with the compiler's version.
pub(crate) fn server_for(compiler: &Path, project: &str, kept: &mut Option<Kept>) -> Result<(Server, String), String> {
    let reused = kept.take().filter(|kept| kept.compiler == compiler).and_then(|mut kept| kept.server.channel.is_usable().then_some(kept));
    match reused {
        Some(Kept { server, version, .. }) => Ok((server, version)),
        None => {
            let version = compiler::supported_version(compiler)?;
            let folder = Path::new(&absolute(project)).parent().map(Path::to_path_buf).ok_or("the tsconfig has no folder")?;
            let server = if SHARING.with(std::cell::Cell::get) { Server::start_shared(compiler, &folder)? } else { Server::start(compiler, &folder)? };
            Ok((server, version))
        }
    }
}

pub(crate) fn session_for(compiler: &Path, project: &str, kept: &mut Option<Kept>) -> Result<Session, String> {
    let (server, version) = server_for(compiler, project, kept)?;
    Session::open_on(server, version.clone(), project).map_err(|(error, server)| {
        *kept = Some(Kept { compiler: compiler.to_path_buf(), version, server });
        error
    })
}

fn answer_line(line: &str, kept: &mut Option<Kept>) -> Answer {
    let job = match serde_json::from_str::<Job>(line) {
        Ok(job) => job,
        Err(error) => return Answer::failed(BAD_REQUEST, error.to_string()),
    };
    let id = job.id;
    let answer = answered_job(job, kept);
    Answer { id, ..answer }
}

fn answered_job(job: Job, kept: &mut Option<Kept>) -> Answer {
    use crate::typescript::rules::typed::served;
    let answered: Box<dyn FnOnce(&mut Option<Kept>) -> Answer> = match job.command.as_deref() {
        Some(served::COMMAND) => Box::new(move |kept| served::answer(&job.args, (job.files, job.settings), kept)),
        Some(super::typecheck::COMMAND) => Box::new(move |kept| super::typecheck::answer(&job.args, kept)),
        Some(other) => return Answer::failed(BAD_REQUEST, format!("unknown command {other}")),
        None => match parse(&job.args) {
            Ok(request) if request.server.is_none() && request.out.is_some() => Box::new(move |kept| answer(&request, kept)),
            Ok(_) => return Answer::failed(BAD_REQUEST, "a served call names an --out file and no server".to_string()),
            Err(error) => return Answer::failed(BAD_REQUEST, error),
        },
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answered(kept))).unwrap_or_else(|panic| {
        let reason = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
        Answer::failed(STOPPED, format!("the engine stopped: {}", reason.unwrap_or_default()))
    })
}

/// `typescript-typed-serve`: answers calls read from standard input, one JSON line each (`{"id": 1, "args": [...]}`),
/// with one JSON line each (`{"status": 0, "stderr": "...", "id": 1}`), until the input ends. Each call runs on a
/// thread of its own as soon as it arrives, and all of them ask the same compiler, so answers come in the order the
/// calls finish; the caller bounds how many it sends at once.
pub fn serve(input: impl BufRead, output: impl Write + Send) -> std::io::Result<()> {
    let output = Mutex::new(output);
    let shared = Mutex::new(None);
    std::thread::scope(|scope| {
        for line in input.lines() {
            let line = line?;
            let (output, shared) = (&output, &shared);
            scope.spawn(move || {
                SHARING.with(|sharing| sharing.set(true));
                let answer = served(&line, shared);
                if let Ok(mut output) = output.lock() {
                    let written = writeln!(output, "{}", serde_json::to_string(&answer).expect("json")).and_then(|()| output.flush());
                    drop(written);
                }
                drop(answer);
                crate::release_freed_memory();
            });
        }
        Ok(())
    })
}

/// Answers one call on its own server of the run's compiler. The first call, and the first after the compiler
/// stopped or a call left it unfit, starts the compiler while later calls wait for it.
fn served(line: &str, shared: &Mutex<Option<Kept>>) -> Answer {
    let Ok(mut current) = shared.lock() else { return Answer::failed(STOPPED, "the typed server stopped".to_string()) };
    let usable = current.as_mut().is_some_and(|kept| kept.server.channel.is_usable());
    if !usable {
        let mut kept = current.take();
        let answer = answer_line(line, &mut kept);
        *current = kept.map(Kept::idle);
        return answer;
    }
    let mut kept = current.as_ref().and_then(Kept::another);
    let started = current.as_ref().map(|kept| (kept.compiler.clone(), kept.server.channel.process_id()));
    drop(current);
    let answer = answer_line(line, &mut kept);
    let ended = kept.as_ref().map(|kept| (kept.compiler.clone(), kept.server.channel.process_id()));
    if ended != started {
        if let Ok(mut current) = shared.lock() {
            if current.as_ref().map(|kept| (kept.compiler.clone(), kept.server.channel.process_id())) == started {
                *current = kept.map(Kept::idle);
            }
        }
    }
    answer
}

/// Hands a call to the run's server and waits for its answer. An error means no server answered: the caller
/// runs the checks itself.
pub fn forward(address: &str, request: &Request) -> std::io::Result<Answer> {
    forward_job(address, &serde_json::json!({ "args": forwarded_args(request) }))
}

/// Hands one job line to the run's server and waits for its answer.
pub fn forward_job(address: &str, job: &serde_json::Value) -> std::io::Result<Answer> {
    exchange(connect(address)?, &job.to_string())
}

fn exchange(mut stream: impl Read + Write, job: &str) -> std::io::Result<Answer> {
    stream.write_all(job.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    serde_json::from_str(&reply).map_err(std::io::Error::other)
}

#[cfg(unix)]
fn connect(address: &str) -> std::io::Result<std::os::unix::net::UnixStream> {
    std::os::unix::net::UnixStream::connect(address)
}

/// A named pipe whose instances are all taken answers "busy" until the server offers the next one.
#[cfg(windows)]
fn connect(address: &str) -> std::io::Result<std::fs::File> {
    const PIPE_BUSY: i32 = 231;
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new().read(true).write(true).open(address) {
            Err(error) if error.raw_os_error() == Some(PIPE_BUSY) && tries < 100 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

#[cfg(test)]
#[path = "serve_tests.rs"]
mod tests;
