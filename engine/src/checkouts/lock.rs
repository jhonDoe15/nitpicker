use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LOCK_ATTEMPTS: usize = 5;
const READ_ATTEMPTS: usize = 4;
const PARTIAL_READ_WAIT: Duration = Duration::from_millis(20);
const WAIT_STEP: Duration = Duration::from_millis(100);
const START_TIME_AFTER_NAME: usize = 19;

pub struct Holder {
    pub pid: u32,
    pub identity: Option<String>,
}

pub fn identity(pid: u32) -> Option<String> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_name = stat.rfind(')').and_then(|end| stat.get(end + 2..))?;
    let started = after_name.split(' ').nth(START_TIME_AFTER_NAME)?;
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{}:{started}", boot.trim()))
}

pub fn namespace() -> String {
    fs::read_link("/proc/self/ns/pid")
        .map(|link| link.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn is_alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        return Path::new(&format!("/proc/{pid}")).exists();
    }
    let filter = format!("PID eq {pid}");
    let id = pid.to_string();
    let (program, args) = match cfg!(windows) {
        true => ("tasklist", vec!["/FI", filter.as_str(), "/NH"]),
        false => ("ps", vec!["-p", id.as_str()]),
    };
    let found = Command::new(program).args(args).stderr(Stdio::null()).output();
    found.is_ok_and(|found| {
        let listed = String::from_utf8_lossy(&found.stdout);
        found.status.success() && (!cfg!(windows) || listed.split_whitespace().any(|word| word == id))
    })
}

pub fn is_same_live_process(holder: &Holder) -> bool {
    let recorded = holder.identity.as_deref().filter(|text| !text.is_empty());
    let current = recorded.and_then(|_| identity(holder.pid));
    is_alive(holder.pid) && (current.is_none() || current.as_deref() == recorded)
}

pub fn parse_pid(text: &str) -> Option<u32> {
    let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|pid| *pid > 0)
}

fn read_holder(lock: &Path) -> std::io::Result<Option<Holder>> {
    for attempt in 0..READ_ATTEMPTS {
        if attempt > 0 {
            sleep(PARTIAL_READ_WAIT);
        }
        let text = String::from_utf8_lossy(&fs::read(lock)?).into_owned();
        let mut lines = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
        if let Some(pid) = lines.next().and_then(parse_pid) {
            let identity = lines.next().map(String::from);
            return Ok(Some(Holder { pid, identity }));
        }
    }
    Ok(None)
}

pub fn suffix() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{:08x}", since.subsec_nanos() ^ std::process::id().rotate_left(16))
}

fn sibling(lock: &Path, name: &str) -> PathBuf {
    let absolute = std::path::absolute(lock).unwrap_or_else(|_| lock.to_path_buf());
    PathBuf::from(format!("{}.{name}", absolute.display()))
}

fn create(lock: &Path, pid: u32) -> std::io::Result<bool> {
    let written = sibling(lock, &format!("{pid}-{}", suffix()));
    let second = identity(pid).map(|found| format!("{found}\n")).unwrap_or_default();
    let mut file = OpenOptions::new().write(true).create_new(true).open(&written)?;
    file.write_all(format!("{pid}\n{second}").as_bytes())?;
    drop(file);
    let linked = fs::hard_link(&written, lock);
    let _ = fs::remove_file(&written);
    match linked {
        Ok(()) => Ok(true),
        Err(problem) if problem.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(problem) => Err(problem),
    }
}

fn live_holder(lock: &Path) -> std::io::Result<Option<u32>> {
    match read_holder(lock) {
        Ok(holder) => Ok(holder.filter(is_same_live_process).map(|holder| holder.pid)),
        Err(problem) if problem.kind() == ErrorKind::NotFound => Ok(None),
        Err(problem) => Err(problem),
    }
}

fn remove_stale(lock: &Path) -> std::io::Result<()> {
    let guard = sibling(lock, "steal");
    if !create(&guard, std::process::id())? {
        match live_holder(&guard)? {
            None => drop(fs::remove_file(&guard)),
            Some(_) => sleep(PARTIAL_READ_WAIT),
        }
        return Ok(());
    }
    let holder = live_holder(lock);
    if matches!(holder, Ok(None)) {
        let _ = fs::remove_file(lock);
    }
    let _ = fs::remove_file(&guard);
    holder.map(drop)
}

pub fn acquire(lock: &Path, pid: u32) -> Result<(), Option<u32>> {
    for attempt in 0..LOCK_ATTEMPTS {
        if attempt > 0 {
            remove_stale(lock).map_err(|_| None)?;
        }
        if create(lock, pid).map_err(|_| None)? {
            return Ok(());
        }
        if let Some(holder) = live_holder(lock).map_err(|_| None)? {
            return Err(Some(holder));
        }
    }
    Err(None)
}

pub fn holds(lock: &Path, pid: u32) -> bool {
    let recorded = fs::read(lock).ok();
    recorded.and_then(|text| parse_pid(&String::from_utf8_lossy(&text))) == Some(pid)
}

pub fn release(lock: &Path, pid: u32) {
    if holds(lock, pid) {
        let _ = fs::remove_file(lock);
    }
}

pub fn waited<T>(lock: &Path, timeout: Duration, operation: impl FnOnce() -> T) -> Option<T> {
    let deadline = Instant::now() + timeout;
    let own = std::process::id();
    loop {
        match acquire(lock, own) {
            Ok(()) => break,
            Err(Some(_)) if Instant::now() <= deadline => sleep(WAIT_STEP),
            Err(_) => return None,
        }
    }
    let result = operation();
    release(lock, own);
    Some(result)
}
