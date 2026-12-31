use super::{Answer, aged, lock, temporary};
use crate::git_changes::run::{self, Failure};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PARALLEL_SLOTS: usize = 32;
const SLOT: &str = "nitpicker-diff-head";
const HEAD: &str = "head";
const HASH_BYTES: usize = 8;
const CLEAN_ATTEMPTS: usize = 5;
const CLEAN_WAIT: Duration = Duration::from_millis(100);

pub struct Lease {
    repository: PathBuf,
    temporary_root: PathBuf,
    lock: PathBuf,
}

fn slot_name(index: usize) -> String {
    match index {
        1 => SLOT.to_string(),
        _ => format!("{SLOT}-{index}"),
    }
}

fn is_slot_lock(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(SLOT).and_then(|rest| rest.strip_suffix(".lock")) else {
        return false;
    };
    let number = rest.strip_prefix('-');
    rest.is_empty() || number.is_some_and(|digits| !digits.starts_with('0') && digits.parse::<u64>().is_ok())
}

fn has_active_slot(folder: &Path, owner: u32, held: &[PathBuf]) -> bool {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| is_slot_lock(&entry.file_name().to_string_lossy()))
        .any(|entry| {
            let lock = entry.path();
            if held.contains(&lock) || lock::acquire(&lock, owner).is_err() {
                return true;
            }
            lock::release(&lock, owner);
            false
        })
}

pub fn lease(root: &Path, checkouts: &Path, owner: u32, held: &[PathBuf]) -> Option<Lease> {
    let repository = temporary::real(root).ok()?;
    let source = repository.to_str()?;
    let hash = Sha256::digest(source.as_bytes());
    let key: String = hash.iter().take(HASH_BYTES).map(|byte| format!("{byte:02x}")).collect();
    let project = checkouts.join(key);
    let used = aged::use_folder(
        &project,
        source,
        owner,
        &|folder| has_active_slot(folder, owner, held),
        |repository| {
            let _ = run::text(Path::new(repository), &["worktree", "prune"]);
        },
    );
    if !used || aged::make_private(&project).is_err() {
        return None;
    }
    let taken = (1..=PARALLEL_SLOTS).map(slot_name).find_map(|name| {
        let lock = project.join(format!("{name}.lock"));
        let free = !held.contains(&lock) && lock::acquire(&lock, owner).is_ok();
        free.then(|| (project.join(name), lock))
    });
    let (temporary_root, lock) = taken?;
    Some(Lease {
        repository,
        temporary_root,
        lock,
    })
}

fn common_git_folder(folder: &Path) -> Option<PathBuf> {
    let found = run::line(folder, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()?;
    temporary::real(Path::new(&found)).ok()
}

fn is_valid_worktree(repository: &Path, worktree: &Path) -> bool {
    if !worktree.join(".git").exists() || temporary::is_sparse(worktree) {
        return false;
    }
    let top = run::line(worktree, &["rev-parse", "--show-toplevel"]).ok();
    let top = top.and_then(|top| temporary::real(Path::new(&top)).ok());
    let common = common_git_folder(worktree);
    top.is_some()
        && top == temporary::real(worktree).ok()
        && common.is_some()
        && common == common_git_folder(repository)
}

fn remove_entry(target: &Path) -> std::io::Result<()> {
    aged::remove_tree(target).or_else(|_| {
        aged::unlock_tree(target);
        aged::remove_tree(target)
    })
}

fn remove_siblings(temporary_root: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(temporary_root)? {
        let entry = entry?;
        if entry.file_name() != HEAD {
            remove_entry(&entry.path())?;
        }
    }
    Ok(())
}

fn update_in_place(temporary_root: &Path, worktree: &Path, commit: &str) -> Option<()> {
    remove_siblings(temporary_root).ok()?;
    let head = run::line(worktree, &["rev-parse", "HEAD"]).ok()?;
    let _ = run::text(worktree, &["update-index", "-q", "--refresh"]);
    run::text(worktree, &["reset", "--hard", "--quiet"]).ok()?;
    run::text(worktree, &["clean", "-ffdx", "--quiet"]).ok()?;
    if head != commit || run::text(worktree, &["symbolic-ref", "-q", "HEAD"]).is_ok() {
        run::text(worktree, &["checkout", "--force", "--detach", "--quiet", commit]).ok()?;
    }
    Some(())
}

fn recreate(repository: &Path, temporary_root: &Path, worktree: &Path, commit: &str) -> Result<(), Failure> {
    let unmade = |problem: std::io::Error| Failure {
        message: format!("cannot remake the head checkout {}: {problem}", worktree.display()),
    };
    let shown = worktree.to_string_lossy();
    if temporary_root.exists() {
        aged::unlock_tree(temporary_root);
    }
    let _ = run::text(repository, &["worktree", "remove", "--force", "--force", &shown]);
    aged::remove_tree(temporary_root).map_err(unmade)?;
    let _ = run::text(repository, &["worktree", "prune"]);
    aged::make_private(temporary_root).map_err(unmade)?;
    run::text(repository, &["worktree", "add", "--detach", &shown, commit]).map(drop)
}

fn prepared(lease: &Lease, commit: &str) -> Result<PathBuf, Failure> {
    let wanted = format!("{commit}^{{commit}}");
    let commit = run::line(
        &lease.repository,
        &["rev-parse", "--verify", "--end-of-options", &wanted],
    )?;
    let worktree = lease.temporary_root.join(HEAD);
    let reused = is_valid_worktree(&lease.repository, &worktree)
        && update_in_place(&lease.temporary_root, &worktree, &commit).is_some();
    if !reused {
        recreate(&lease.repository, &lease.temporary_root, &worktree, &commit)?;
    }
    temporary::real(&worktree).map_err(|problem| Failure {
        message: format!("cannot resolve the head checkout {}: {problem}", worktree.display()),
    })
}

pub fn prepare(lease: Lease, commit: &str, owner: u32) -> Result<Answer, Failure> {
    match prepared(&lease, commit) {
        Ok(worktree) => Ok(Answer {
            temporary_root: worktree.parent().map(Path::to_path_buf),
            worktree_root: Some(worktree),
            lock: Some(lease.lock),
            warning: None,
        }),
        Err(problem) => {
            lock::release(&lease.lock, owner);
            Err(problem)
        }
    }
}

pub fn release(owner: u32, lock: &Path, worktree: &Path, temporary_root: &Path) -> Option<String> {
    let clean = || -> Result<(), String> {
        remove_siblings(temporary_root).map_err(|problem| problem.to_string())?;
        if worktree.join(".git").exists() {
            run::text(worktree, &["clean", "-ffdx", "--quiet"]).map_err(|problem| problem.message)?;
        }
        Ok(())
    };
    let mut cleaned = clean();
    for _ in 1..CLEAN_ATTEMPTS {
        if cleaned.is_ok() {
            break;
        }
        std::thread::sleep(CLEAN_WAIT);
        cleaned = clean();
    }
    lock::release(lock, owner);
    let problem = cleaned.err()?;
    let first = problem.trim().split('\n').next().unwrap_or_default().trim();
    Some(format!(
        "could not clean the reusable head checkout {} ({first}); it will be cleaned on the next run",
        worktree.display()
    ))
}
