use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct Failure {
    pub message: String,
}

pub fn output(root: &Path, args: &[&str], environment: &[(&str, &str)]) -> Result<Vec<u8>, Failure> {
    let result = Command::new("git")
        .args(["-c", "checkout.workers=4"])
        .args(args)
        .current_dir(root)
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .output()
        .map_err(|problem| failure(root, args, &problem.to_string()))?;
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

pub fn fed(root: &Path, args: &[&str], input: &str) -> Option<Vec<u8>> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let result = std::thread::scope(|scope| {
        scope.spawn(move || stdin.write_all(input.as_bytes()));
        child.wait_with_output()
    })
    .ok()?;
    result.status.success().then_some(result.stdout)
}

fn failure(root: &Path, args: &[&str], detail: &str) -> Failure {
    Failure {
        message: format!("git {} failed in {}: {detail}", args.join(" "), root.display()),
    }
}
