//! `git-checkout --request <file> [--out <file>]`: the worktrees a run checks a commit out into. The request is
//! `{root, owner, action, ...}`, where `owner` is the process that holds the checkout until it asks to `remove` it:
//! locks and owner records name that process, so they outlive this one. `add` makes a temporary worktree, `head`
//! takes a reusable head checkout or else a temporary one, and `remove` cleans either.
mod aged;
mod cone;
mod lock;
mod reusable;
mod temporary;

use crate::cli::args::{self, Args};
use crate::git_changes::run::Failure;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const COMMAND: &str = "git-checkout";

#[derive(Deserialize)]
struct Request {
    root: String,
    owner: u32,
    #[serde(flatten)]
    action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Action {
    Add(temporary::Wanted),
    Head {
        #[serde(flatten)]
        wanted: temporary::Wanted,
        #[serde(default)]
        checkouts_root: Option<String>,
        #[serde(default)]
        held: Vec<PathBuf>,
    },
    Remove {
        worktree_root: PathBuf,
        temporary_root: PathBuf,
        #[serde(default)]
        lock: Option<PathBuf>,
    },
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    worktree_root: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temporary_root: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lock: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let text = args::read(&arguments.required(request, "--request"));
    let request: Request =
        serde_json::from_str(&text).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: bad request: {problem}")));
    let answer = answer(&request).unwrap_or_else(|failure| args::fail(&failure));
    args::emit(out.as_deref(), &serde_json::to_string(&answer).expect("strings"));
}

fn answer(request: &Request) -> Result<Answer, String> {
    let root = Path::new(&request.root);
    let owner = request.owner;
    let done = match &request.action {
        Action::Add(wanted) => temporary::add(root, owner, wanted),
        Action::Head {
            wanted,
            checkouts_root,
            held,
        } => head(root, owner, wanted, checkouts_root.as_deref(), held),
        Action::Remove {
            worktree_root,
            temporary_root,
            lock,
        } => Ok(Answer {
            warning: match lock {
                Some(lock) => reusable::release(owner, lock, worktree_root, temporary_root),
                None => temporary::remove(root, worktree_root, temporary_root),
            },
            ..Answer::default()
        }),
    };
    done.map_err(|problem| problem.message)
}

fn head(
    root: &Path,
    owner: u32,
    wanted: &temporary::Wanted,
    checkouts_root: Option<&str>,
    held: &[PathBuf],
) -> Result<Answer, Failure> {
    let reusable = wanted.is_whole_head();
    let lease = checkouts_root
        .filter(|_| reusable)
        .and_then(|folder| reusable::lease(root, Path::new(folder), owner, held));
    match lease {
        Some(lease) => reusable::prepare(lease, &wanted.commit, owner),
        None => temporary::add(root, owner, wanted),
    }
}
