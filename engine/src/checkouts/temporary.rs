use super::{Answer, aged, cone, lock};
use crate::git_changes::run::{self, Failure};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

const PREFIX: &str = "nitpicker-diff-";
const OWNER_FILE: &str = "owner";
const NAME_ATTEMPTS: usize = 100;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wanted {
    pub commit: String,
    directory_name: String,
    #[serde(default)]
    cone: Vec<String>,
}

impl Wanted {
    pub fn is_whole_head(&self) -> bool {
        self.directory_name == "head" && self.cone.is_empty()
    }
}

pub fn real(path: &Path) -> std::io::Result<PathBuf> {
    let found = fs::canonicalize(path)?;
    let plain = found.to_str().and_then(|text| {
        let shared = text.strip_prefix(r"\\?\UNC\").map(|rest| format!(r"\\{rest}"));
        shared.or_else(|| text.strip_prefix(r"\\?\").map(String::from))
    });
    Ok(plain.map(PathBuf::from).unwrap_or(found))
}

fn temporary_directory() -> std::io::Result<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["TEMP", "TMP"]
    } else {
        &["TMPDIR", "TMP", "TEMP", "TEMPDIR"]
    };
    let set = names
        .iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty());
    let unset = || match cfg!(windows) {
        true => std::env::temp_dir(),
        false => PathBuf::from("/tmp"),
    };
    real(&set.map(PathBuf::from).unwrap_or_else(unset))
}

fn unmade(problem: std::io::Error) -> Failure {
    Failure {
        message: format!("cannot make a temporary worktree folder: {problem}"),
    }
}

fn new_folder() -> std::io::Result<PathBuf> {
    let parent = temporary_directory()?;
    let mut made = Err(std::io::ErrorKind::AlreadyExists.into());
    for attempt in 0..NAME_ATTEMPTS {
        let folder = parent.join(format!("{PREFIX}{}{attempt}", lock::suffix()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        made = builder.create(&folder).map(|()| folder);
        if made.is_ok() {
            break;
        }
    }
    made
}

fn is_abandoned(temporary_root: &Path) -> bool {
    let Ok(record) = fs::read_to_string(temporary_root.join(OWNER_FILE)) else {
        return false;
    };
    let mut lines = record.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
    let pid = lines
        .next()
        .and_then(|line| line.parse::<u32>().ok())
        .filter(|pid| *pid > 0);
    let identity = lines.next().map(String::from);
    let namespace = lines.next();
    let Some(pid) = pid.filter(|_| namespace == Some(lock::namespace().as_str())) else {
        return false;
    };
    !lock::is_same_live_process(&lock::Holder { pid, identity })
}

fn remove_stale(root: &Path) {
    let Ok(listed) = run::text(root, &["worktree", "list", "--porcelain"]) else {
        return;
    };
    for line in listed.lines() {
        let Some(worktree) = line.strip_prefix("worktree ").map(str::trim) else {
            continue;
        };
        let temporary = Path::new(worktree).parent().unwrap_or(Path::new(""));
        let name = temporary.file_name().and_then(|name| name.to_str());
        if !name.is_some_and(|name| name.starts_with(PREFIX)) || !is_abandoned(temporary) {
            continue;
        }
        if run::text(root, &["worktree", "remove", "--force", "--force", worktree]).is_ok() {
            let _ = aged::remove_tree(temporary);
        }
    }
}

pub fn is_sparse(worktree: &Path) -> bool {
    let Ok(pointer) = fs::read_to_string(worktree.join(".git")) else {
        return false;
    };
    let folder = pointer.strip_prefix("gitdir:").unwrap_or(&pointer).trim();
    worktree.join(folder).join("info").join("sparse-checkout").exists()
}

fn unregister(root: &Path, worktree: &str) -> Result<(), Failure> {
    if run::text(root, &["worktree", "remove", "--force", worktree]).is_err() {
        run::text(root, &["worktree", "prune"])?;
    }
    Ok(())
}

fn check_out_cone(root: &Path, worktree: &Path, commit: &str, folders: &[String]) -> Result<(), Failure> {
    let pointer = fs::read_to_string(worktree.join(".git")).map_err(unmade)?;
    let git_folder = worktree.join(pointer.strip_prefix("gitdir:").unwrap_or(&pointer).trim());
    let info = git_folder.join("info");
    fs::create_dir_all(&info).map_err(unmade)?;
    fs::write(info.join("sparse-checkout"), cone::patterns(folders)).map_err(unmade)?;
    let sparse = ["-c", "core.sparseCheckout=true", "-c", "core.sparseCheckoutCone=true"];
    run::text(worktree, &[&sparse[..], &["checkout", "--detach", commit]].concat())?;
    if cone::breaks_links(worktree, commit, folders).unwrap_or(true) {
        let shown = worktree.to_string_lossy();
        unregister(root, &shown)?;
        run::text(root, &["worktree", "add", "--detach", &shown, commit])?;
    }
    Ok(())
}

pub fn add(root: &Path, owner: u32, wanted: &Wanted) -> Result<Answer, Failure> {
    remove_stale(root);
    let temporary = new_folder().map_err(unmade)?;
    let record = format!(
        "{owner}\n{}\n{}",
        lock::identity(owner).unwrap_or_default(),
        lock::namespace()
    );
    let worktree = temporary.join(&wanted.directory_name);
    let shown = worktree.to_string_lossy().into_owned();
    let sparse = !wanted.cone.is_empty();
    let commit = wanted.commit.as_str();
    let mut arguments = vec!["worktree", "add"];
    arguments.extend(sparse.then_some("--no-checkout"));
    arguments.extend(["--detach", shown.as_str(), commit]);
    let registered = fs::write(temporary.join(OWNER_FILE), record)
        .map_err(unmade)
        .and_then(|()| run::text(root, &arguments));
    let created = registered.is_ok();
    let added = registered.and_then(|_| match sparse {
        true => check_out_cone(root, &worktree, commit, &wanted.cone),
        false => Ok(()),
    });
    if let Err(problem) = added {
        discard(root, created.then_some(&worktree), &temporary);
        return Err(problem);
    }
    Ok(Answer {
        worktree_root: Some(worktree),
        temporary_root: Some(temporary),
        ..Answer::default()
    })
}

fn discard(root: &Path, worktree: Option<&PathBuf>, temporary: &Path) -> Option<String> {
    let shown = worktree.map(|worktree| worktree.to_string_lossy());
    let removed = shown
        .as_ref()
        .map(|worktree| run::text(root, &["worktree", "remove", "--force", worktree]));
    if let Err(problem) = aged::remove_tree(temporary) {
        return Some(problem.to_string());
    }
    match (removed, shown) {
        (Some(Err(_)), Some(worktree)) => unregister(root, &worktree).err().map(|problem| problem.message),
        _ => None,
    }
}

pub fn remove(root: &Path, worktree: &Path, temporary: &Path) -> Option<String> {
    let problem = discard(root, Some(&worktree.to_path_buf()), temporary)?;
    let first = problem.trim().split('\n').next().unwrap_or_default().trim();
    Some(format!(
        "could not remove the temporary worktree {} ({first}); \
         delete it and run git worktree prune once the build has stopped",
        temporary.display()
    ))
}
