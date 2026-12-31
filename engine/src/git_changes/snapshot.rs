use super::run::{self, Failure};
use std::fs::{File, FileTimes};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OWN_LIST: &str = ":(top,exclude,glob)**/reports/quality/*/undeclared-projects.txt";
const FIX_COPIES: &str = ":(top,exclude,glob)**/.*.nitpicker-fix";
const KINDS: [&str; 2] = ["diff", "snapshot"];
const IDENTITY: [(&str, &str); 6] = [
    ("GIT_AUTHOR_NAME", "nitpicker"),
    ("GIT_AUTHOR_EMAIL", "nitpicker@localhost"),
    ("GIT_AUTHOR_DATE", "1970-01-01T00:00:00Z"),
    ("GIT_COMMITTER_NAME", "nitpicker"),
    ("GIT_COMMITTER_EMAIL", "nitpicker@localhost"),
    ("GIT_COMMITTER_DATE", "1970-01-01T00:00:00Z"),
];

pub fn capture(root: &Path, head: &str) -> Result<String, Failure> {
    let index = root.join(run::line(root, &["rev-parse", "--git-path", "index"])?);
    let copy = IndexCopy::of(&index)?;
    let path = copy.file().to_string_lossy().into_owned();
    let environment = [("GIT_INDEX_FILE", path.as_str())];
    add_all_but_new_reports(root, &environment)?;
    let tree = run::text_in(root, &["write-tree"], &environment)?;
    commit_over_head(root, tree.trim(), head)
}

fn add_all_but_new_reports(root: &Path, environment: &[(&str, &str)]) -> Result<(), Failure> {
    run::output(root, &["add", "--update", "--", ":/"], environment)?;
    let others: Vec<String> = new_report_folders(root, environment)?
        .into_iter()
        .map(|folder| format!(":(top,exclude,literal){folder}"))
        .collect();
    let mut args = vec!["add", "--all", "--", ":/", OWN_LIST, FIX_COPIES];
    args.extend(others.iter().map(String::as_str));
    run::output(root, &args, environment)?;
    Ok(())
}

pub fn new_report_folders(root: &Path, environment: &[(&str, &str)]) -> Result<Vec<String>, Failure> {
    let reports = KINDS.map(|kind| format!(":(top,glob)**/reports/quality/{kind}/**/report.sarif"));
    let mut args = vec!["ls-files", "--others", "--exclude-standard", "-z", "--"];
    args.extend(reports.iter().map(String::as_str));
    let listed = run::text_in(root, &args, environment)?;
    let mut folders: Vec<String> = Vec::new();
    for folder in listed.split('\0').filter(|file| !file.is_empty()).map(report_folder) {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    Ok(folders)
}

fn report_folder(file: &str) -> String {
    let ends_line = ['\n', '\r', '\u{2028}', '\u{2029}'];
    let found = KINDS.iter().flat_map(|kind| {
        let marker = format!("reports/quality/{kind}/");
        let ends: Vec<usize> = file.match_indices(&marker).map(|(at, _)| at + marker.len()).collect();
        ends
    });
    match found.filter(|end| !file[*end..].contains(ends_line)).min() {
        Some(end) => file[..end - 1].to_string(),
        None => file.to_string(),
    }
}

fn commit_over_head(root: &Path, tree: &str, head: &str) -> Result<String, Failure> {
    let head_tree = format!("{head}^{{tree}}");
    if tree == run::line(root, &["rev-parse", &head_tree])? {
        return Ok(head.to_string());
    }
    let args = ["commit-tree", tree, "-p", head, "-m", "nitpicker working tree"];
    Ok(run::text_in(root, &args, &IDENTITY)?.trim().to_string())
}

struct IndexCopy {
    folder: PathBuf,
}

impl IndexCopy {
    fn of(index: &Path) -> Result<IndexCopy, Failure> {
        static COPIES: AtomicUsize = AtomicUsize::new(0);
        let number = COPIES.fetch_add(1, Ordering::Relaxed);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let name = format!("nitpicker-index-{}-{number}-{}", std::process::id(), since.as_nanos());
        let copy = IndexCopy {
            folder: std::env::temp_dir().join(name),
        };
        std::fs::create_dir(&copy.folder).map_err(|problem| unreadable(&copy.folder, &problem))?;
        if index.exists() {
            copy_with_times(index, &copy.file()).map_err(|problem| unreadable(index, &problem))?;
        }
        Ok(copy)
    }

    fn file(&self) -> PathBuf {
        self.folder.join("index")
    }
}

impl Drop for IndexCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn copy_with_times(from: &Path, to: &Path) -> std::io::Result<()> {
    let metadata = std::fs::metadata(from)?;
    std::io::copy(&mut File::open(from)?, &mut File::create(to)?)?;
    let times = FileTimes::new()
        .set_accessed(whole_seconds(metadata.accessed()?))
        .set_modified(whole_seconds(metadata.modified()?));
    File::options().write(true).open(to)?.set_times(times)
}

fn whole_seconds(time: SystemTime) -> SystemTime {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    UNIX_EPOCH + Duration::from_secs(since.as_secs())
}

fn unreadable(path: &Path, problem: &std::io::Error) -> Failure {
    Failure {
        message: format!("cannot copy the git index at {}: {problem}", path.display()),
    }
}
