use super::COMPUTE;
use super::request::write_whole;
use serde_json::json;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HEARTBEAT: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(20);

/// Runs the computation in a process of its own, so a crash is told from a slow run: it writes `status.json` when
/// that process ends, and a heartbeat until then.
pub fn watch(folder: &Path) {
    let (orphaned, gone) = mpsc::channel();
    std::thread::spawn(move || {
        let mut ignored = [0; 64];
        while matches!(std::io::stdin().read(&mut ignored), Ok(read) if read > 0) {}
        let _ = orphaned.send(());
    });
    let status = |passed: bool| drop(write_whole(&folder.join("status.json"), &json!({"passed": passed})));
    let started = std::env::current_exe().and_then(|binary| {
        Command::new(binary)
            .arg(super::COMMAND)
            .arg(folder)
            .arg(COMPUTE)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    let Ok(mut child) = started else {
        status(false);
        return;
    };
    let beat = folder.join("heartbeat");
    let mut last: Option<Instant> = None;
    loop {
        match child.try_wait() {
            Ok(Some(ended)) => return status(ended.success()),
            Err(_) => return status(false),
            Ok(None) => {}
        }
        let is_due = last.is_none_or(|at| at.elapsed() >= HEARTBEAT);
        let is_lost = is_due && std::fs::write(&beat, "").is_err();
        if is_lost || gone.try_recv().is_ok() {
            drop(child.kill());
            drop(child.wait());
            drop(std::fs::remove_dir_all(folder));
            return;
        }
        if is_due {
            last = Some(Instant::now());
        }
        std::thread::sleep(POLL);
    }
}
