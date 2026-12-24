//! Which git commands change a repository. A `None` operand is one the file does not spell out.

const ALWAYS: [&str; 24] = [
    "add", "am", "apply", "checkout", "cherry-pick", "clean", "commit", "commit-tree", "fetch", "gc", "init",
    "merge", "mv", "pull", "push", "rebase", "reset", "restore", "revert", "rm", "switch", "update-index",
    "update-ref", "worktree",
];

const CONFIG_EDITS: [&str; 5] = ["--unset", "--unset-all", "--add", "--remove-section", "--rename-section"];
const CONFIG_READS: [&str; 6] = ["--get", "--get-all", "--get-regexp", "--list", "-l", "--show-origin"];
const CONFIG_ELSEWHERE: [&str; 3] = ["--global", "--system", "--file"];
const LISTINGS: [&str; 9] =
    ["-a", "-l", "-r", "--contains", "--list", "--merged", "--no-merged", "--points-at", "--show-current"];
const REMOTE_EDITS: [&str; 6] = ["add", "prune", "remove", "rename", "rm", "set-url"];

pub fn writes(command: &str, rest: &[Option<String>]) -> bool {
    let has = |flags: &[&str]| rest.iter().flatten().any(|argument| flags.contains(&argument.as_str()));
    let operands: Vec<Option<&str>> =
        rest.iter().map(Option::as_deref).filter(|argument| !argument.is_some_and(|text| text.starts_with('-'))).collect();
    let first = operands.first().copied().flatten();
    match command {
        "config" => !has(&CONFIG_ELSEWHERE) && !has(&CONFIG_READS) && (has(&CONFIG_EDITS) || operands.len() > 1),
        "branch" | "tag" => !has(&LISTINGS) && (!operands.is_empty() || has(&["-d", "-D", "-m", "-M"])),
        "remote" => first.is_some_and(|edit| REMOTE_EDITS.contains(&edit)),
        "stash" => !matches!(first, Some("list" | "show")),
        "worktree" => !matches!(first, Some("list")),
        "symbolic-ref" => operands.len() > 1,
        _ => ALWAYS.contains(&command),
    }
}
