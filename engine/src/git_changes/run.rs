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

fn failure(root: &Path, args: &[&str], detail: &str) -> Failure {
    Failure {
        message: format!("git {} failed in {}: {detail}", args.join(" "), root.display()),
    }
}
