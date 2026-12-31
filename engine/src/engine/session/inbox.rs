//! The inbox folder of a session, the only way callers reach it: files, no sockets, the same on every platform.
//! The session writes `session.json` (its process id and settings fingerprint) and rewrites `alive` with the time
//! every half second. A caller writes `<id>.<suffix>.part` and renames it to `<id>.<suffix>`; the session claims it by
//! renaming it to `<id>.<suffix>.taken` and answers with `<id>.answer.json` (renamed from `.part` once whole). A file
//! named `finish` ends the session once every request is answered. `engine/README.md` describes the files.
use crate::engine::stop::Stop;
use callers::Caller;
use serde_json::{Value, json};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod callers;

const SESSION: &str = "session.json";
const ALIVE: &str = "alive";
const FINISH: &str = "finish";
const ANSWER: &str = ".answer.json";
/// How old `alive` may be before callers take the session for dead.
const STALE: Duration = Duration::from_secs(10);
/// As `STALE`, where the system shows the session's process still there (a suspended machine, a stopped process):
/// a caller that serves a request the session also serves writes the same files at the same time.
const STALE_RUNNING: Duration = Duration::from_secs(120);

/// How long after a change of the folder a file may still arrive without a new time of the folder: the clock that
/// stamps files stands still for some milliseconds.
const SETTLED: Duration = Duration::from_millis(20);
/// How often the folder is listed when its time does not change, for systems that stamp folders late or roughly.
const RELISTED: Duration = Duration::from_millis(100);

pub struct Inbox {
    folder: PathBuf,
    beating: Arc<AtomicBool>,
    listed: Cell<Option<(SystemTime, Instant)>>,
    seen: Cell<Look>,
    finish: Cell<bool>,
}

/// What a look at the inbox folder tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Same,
    /// Files may have come or gone since the last time this was the answer.
    Changed,
    Gone,
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

/// Writes `text` to `path` whole: to `<path>.part` first, then renamed.
pub fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    let part = PathBuf::from(format!("{}.part", path.display()));
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path)
}

impl Inbox {
    /// Announces the session in `folder` and starts its heartbeat.
    pub fn open(folder: &Path) -> Result<Inbox, String> {
        let beating = Arc::new(AtomicBool::new(true));
        let alive = folder.join(ALIVE);
        let beat = move || write_whole(&alive, &now_ms().to_string());
        beat().map_err(|problem| format!("cannot write in {}: {problem}", folder.display()))?;
        let session = json!({ "pid": std::process::id(), "fingerprint": crate::engine::settings::fingerprint() });
        write_whole(&folder.join(SESSION), &session.to_string())
            .map_err(|problem| format!("cannot write in {}: {problem}", folder.display()))?;
        let (flag, alive) = (beating.clone(), folder.join(ALIVE));
        std::thread::spawn(move || {
            while flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
                if flag.load(Ordering::Relaxed) {
                    let _ = write_whole(&alive, &now_ms().to_string());
                }
            }
        });
        Ok(Inbox {
            folder: folder.to_path_buf(),
            beating,
            listed: Cell::new(None),
            seen: Cell::new(Look::Changed),
            finish: Cell::new(false),
        })
    }

    /// Whether the folder is worth listing again: one question to the file system, where a listing takes several.
    fn look(&self) -> Look {
        let Ok(folder) = std::fs::metadata(&self.folder) else {
            return Look::Gone;
        };
        if !folder.is_dir() {
            return Look::Gone;
        }
        let Ok(changed) = folder.modified() else {
            return Look::Changed;
        };
        let settled = changed.elapsed().is_ok_and(|age| age > SETTLED);
        let same = |(known, listed): (SystemTime, Instant)| known == changed && listed.elapsed() < RELISTED;
        if settled && self.listed.get().is_some_and(same) {
            return Look::Same;
        }
        self.listed.set(settled.then(|| (changed, Instant::now())));
        Look::Changed
    }

    /// Claims the requests that arrived (see `take`), and notes whether the build finished or removed the folder.
    pub fn arrived(&self, suffixes: &[&str]) -> Vec<(usize, String, PathBuf)> {
        self.seen.set(self.look());
        if self.seen.get() != Look::Changed {
            return Vec::new();
        }
        self.finish.set(self.finishing());
        self.take(suffixes)
    }

    /// Whether the build had finished when `arrived` last listed the folder.
    pub fn finished(&self) -> bool {
        self.finish.get()
    }

    /// Whether the folder was gone at the last `arrived`.
    pub fn is_gone(&self) -> bool {
        self.seen.get() == Look::Gone
    }

    /// Claims the requests that arrived, by kind (the place of their suffix in `suffixes`) and oldest first: their
    /// kinds, their ids and the paths they are read from now.
    pub fn take(&self, suffixes: &[&str]) -> Vec<(usize, String, PathBuf)> {
        let Ok(listed) = std::fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut found: Vec<(usize, SystemTime, String, PathBuf)> = listed
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let of = |suffix: &&str| name.strip_suffix(suffix)?.strip_suffix('.');
                let (kind, id) = suffixes
                    .iter()
                    .enumerate()
                    .find_map(|(kind, suffix)| Some((kind, of(suffix)?)))?;
                let id = id.to_string();
                Some((
                    kind,
                    entry
                        .metadata()
                        .and_then(|metadata| metadata.modified())
                        .unwrap_or(UNIX_EPOCH),
                    id,
                    entry.path(),
                ))
            })
            .collect();
        found.sort();
        found
            .into_iter()
            .filter_map(|(kind, _, id, path)| {
                let taken = PathBuf::from(format!("{}.taken", path.display()));
                std::fs::rename(&path, &taken).ok().map(|()| (kind, id, taken))
            })
            .collect()
    }

    /// Answers a request and removes its claimed file.
    pub fn answer<T>(&self, id: &str, request: &Path, result: &Result<T, Stop>) {
        let answer = match result {
            Ok(_) => json!({ "status": "done" }),
            Err(stopped) => json!({ "status": "failed", "exit": stopped.status, "reason": stopped.line }),
        };
        if let Err(problem) = write_whole(&self.folder.join(format!("{id}{ANSWER}")), &answer.to_string()) {
            eprintln!("session: cannot answer {id}: {problem}");
        }
        let _ = std::fs::remove_file(request);
    }

    pub fn finishing(&self) -> bool {
        self.folder.join(FINISH).exists()
    }

    /// What the build wrote in the `finish` file.
    pub fn plan(&self) -> String {
        std::fs::read_to_string(self.folder.join(FINISH)).unwrap_or_default()
    }

    /// Takes the session's files away: callers that come later run on their own.
    pub fn close(&self) {
        self.beating.store(false, Ordering::Relaxed);
        for name in [SESSION, ALIVE, FINISH] {
            let _ = std::fs::remove_file(self.folder.join(name));
        }
    }
}

/// Why a caller cannot hand its request to the session in `folder`, if it can.
fn usable(folder: &Path) -> Result<(), String> {
    let session = std::fs::read_to_string(folder.join(SESSION)).map_err(|_| "no session".to_string())?;
    let session: Value = serde_json::from_str(&session).map_err(|_| "no session".to_string())?;
    if session["fingerprint"].as_str() != Some(crate::engine::settings::fingerprint().as_str()) {
        return Err("the session runs with other settings, folder or JAVA_HOME".into());
    }
    alive(folder, session["pid"].as_u64())
}

/// Whether the session's heartbeat is fresh and, where the system shows processes as folders, its process exists.
fn alive(folder: &Path, pid: Option<u64>) -> Result<(), String> {
    let beat = std::fs::read_to_string(folder.join(ALIVE))
        .ok()
        .and_then(|text| text.trim().parse::<u128>().ok());
    let shown = Path::new("/proc/self").is_dir();
    let running = shown && pid.is_some_and(|pid| Path::new(&format!("/proc/{pid}")).exists());
    let stale = if running { STALE_RUNNING } else { STALE };
    let fresh = beat.is_some_and(|beat| now_ms().saturating_sub(beat) < stale.as_millis());
    if fresh && (running || !shown) {
        Ok(())
    } else {
        Err("the session ended".into())
    }
}

/// Hands `request` to the session in `folder` and waits for its answer. `Ok` once the session served it; `Err` with
/// the reason when there is no usable session, it ended first or it could not serve the request: the caller then
/// serves the request itself.
pub fn submit(folder: &Path, suffix: &str, request: &str) -> Result<(), String> {
    usable(folder)?;
    let session = std::fs::read_to_string(folder.join(SESSION))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let pid = session.and_then(|session| session["pid"].as_u64());
    let id = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    );
    let caller = Caller::announce(folder, &id);
    let path = folder.join(format!("{id}.{suffix}"));
    write_whole(&path, request).map_err(|problem| format!("cannot write in {}: {problem}", folder.display()))?;
    let answer = folder.join(format!("{id}{ANSWER}"));
    let mut pause = Duration::from_millis(2);
    loop {
        if let Some(found) = read_answer(&answer) {
            caller.served();
            return found;
        }
        if let Err(problem) = alive(folder, pid) {
            let _ = std::fs::remove_file(&path);
            return read_answer(&answer).unwrap_or(Err(problem));
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(25));
    }
}

fn read_answer(answer: &Path) -> Option<Result<(), String>> {
    let text = std::fs::read_to_string(answer).ok()?;
    let _ = std::fs::remove_file(answer);
    let answer: Value = serde_json::from_str(&text).unwrap_or_default();
    Some(match answer["status"].as_str() {
        Some("done") => Ok(()),
        _ => Err(format!(
            "the session could not serve it: {}",
            answer["reason"].as_str().unwrap_or("no reason given")
        )),
    })
}

#[cfg(test)]
mod tests;
