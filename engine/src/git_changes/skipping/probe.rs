use super::inputs::{Change, Kind};
use crate::git_changes::run;
use std::path::Path;

const LARGE_FILE_BYTES: u64 = 1024 * 1024;
const PRIVATE_KEY_HEADER: &str = concat!("-----BEGIN [A-Z ]*", "PRIVATE KEY");

fn size(root: &Path, commit: &str, file: &str) -> Option<u64> {
    let name = format!("{commit}:{file}");
    run::line(root, &["cat-file", "-s", &name]).ok()?.parse().ok()
}

fn holds_key(root: &Path, commit: &str, file: &str) -> bool {
    let literal = format!(":(literal){file}");
    let args = [
        "grep",
        "-q",
        "-I",
        "-E",
        "-e",
        PRIVATE_KEY_HEADER,
        commit,
        "--",
        &literal,
    ];
    run::status(root, &args) != Some(1)
}

fn changes_nothing(root: &Path, commit: &str, file: &str) -> bool {
    size(root, commit, file).is_some_and(|size| size <= LARGE_FILE_BYTES) && !holds_key(root, commit, file)
}

pub fn reads_content(root: &Path, (merge_base, head): (&str, &str), change: &Change) -> bool {
    change.kind != Kind::Modified
        || !(changes_nothing(root, merge_base, change.path) && changes_nothing(root, head, change.path))
}
