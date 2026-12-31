use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10 * 60);

pub struct Failure {
    pub message: String,
}

pub fn output(root: &Path, args: &[&str], environment: &[(&str, &str)]) -> Result<Vec<u8>, Failure> {
    let mut command = Command::new("git");
    command
        .args(["-c", "checkout.workers=4"])
        .args(args)
        .current_dir(root)
        .envs(environment.iter().copied());
    let result = finished(command, "").map_err(|problem| failure(root, args, &problem.to_string()))?;
    if result.status.success() {
        return Ok(result.stdout);
    }
    let stderr = String::from_utf8_lossy(&result.stderr);
    let stdout = String::from_utf8_lossy(&result.stdout);
    let detail = [stderr.trim(), stdout.trim()].into_iter().find(|text| !text.is_empty());
    Err(failure(root, args, detail.unwrap_or("no diagnostic output")))
}

pub fn text(root: &Path, args: &[&str]) -> Result<String, Failure> {
    text_in(root, args, &[])
}

pub fn text_in(root: &Path, args: &[&str], environment: &[(&str, &str)]) -> Result<String, Failure> {
    output(root, args, environment).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn line(root: &Path, args: &[&str]) -> Result<String, Failure> {
    text(root, args).map(|found| found.trim().to_string())
}

pub fn status(root: &Path, args: &[&str]) -> Option<i32> {
    let mut command = Command::new("git");
    command.args(args).current_dir(root);
    finished(command, "").ok()?.status.code()
}

pub fn fed(root: &Path, args: &[&str], input: &str) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command.args(args).current_dir(root);
    let result = finished(command, input).ok()?;
    result.status.success().then_some(result.stdout)
}

fn finished(mut command: Command, input: &str) -> std::io::Result<Output> {
    let child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let id = child.id();
    let (done, waiting) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            if waiting.recv_timeout(TIMEOUT) == Err(RecvTimeoutError::Timeout) {
                stop(id);
            }
        });
        let result = fed_to_end(child, input);
        drop(done);
        result
    })
}

fn fed_to_end(mut child: Child, input: &str) -> std::io::Result<Output> {
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        scope.spawn(move || stdin.map(|mut pipe| pipe.write_all(input.as_bytes())));
        child.wait_with_output()
    })
}

fn stop(id: u32) {
    let killer = if cfg!(windows) { "taskkill" } else { "kill" };
    let flags: &[&str] = if cfg!(windows) { &["/F", "/PID"] } else { &["-9"] };
    let _ = Command::new(killer).args(flags).arg(id.to_string()).status();
}

fn failure(root: &Path, args: &[&str], detail: &str) -> Failure {
    Failure {
        message: format!("git {} failed in {}: {detail}", args.join(" "), root.display()),
    }
}
