//! Which git commands change a repository. A `None` operand is one the file does not spell out.

const ALWAYS: [&str; 25] = [
    "add",
    "am",
    "apply",
    "checkout",
    "checkout-index",
    "cherry-pick",
    "clean",
    "commit",
    "commit-tree",
    "fetch",
    "gc",
    "init",
    "merge",
    "mv",
    "pull",
    "push",
    "read-tree",
    "rebase",
    "reset",
    "restore",
    "revert",
    "rm",
    "switch",
    "update-index",
    "update-ref",
];
/// Commands that write the index or the files it lists.
const INDEX: [&str; 18] = [
    "add",
    "am",
    "apply",
    "checkout",
    "checkout-index",
    "cherry-pick",
    "commit",
    "merge",
    "mv",
    "pull",
    "read-tree",
    "rebase",
    "reset",
    "restore",
    "revert",
    "rm",
    "switch",
    "update-index",
];
const DRY_RUN_SHORT: [&str; 5] = ["add", "clean", "mv", "push", "rm"];
const APPLY_CHECKS: [&str; 4] = ["--check", "--numstat", "--stat", "--summary"];

const CONFIG_EDITS: [&str; 7] = [
    "--add",
    "--remove-section",
    "--rename-section",
    "--replace-all",
    "--unset",
    "--unset-all",
    "unset",
];
const CONFIG_READS: [&str; 9] = [
    "--get",
    "--get-all",
    "--get-color",
    "--get-colorbool",
    "--get-regexp",
    "--get-urlmatch",
    "--list",
    "-l",
    "--show-origin",
];
const CONFIG_ELSEWHERE: [&str; 4] = ["--file", "--global", "--system", "-f"];
const CONFIG_VALUED: [&str; 3] = ["--blob", "--default", "--type"];

const BRANCH_EDITS: [&str; 10] = [
    "--copy",
    "--delete",
    "--move",
    "--unset-upstream",
    "-C",
    "-D",
    "-M",
    "-c",
    "-d",
    "-m",
];
const BRANCH_LISTINGS: [&str; 16] = [
    "--all",
    "--contains",
    "--format",
    "--list",
    "--merged",
    "--no-contains",
    "--no-merged",
    "--points-at",
    "--remotes",
    "--show-current",
    "--sort",
    "-a",
    "-l",
    "-r",
    "-v",
    "-vv",
];
const TAG_EDITS: [&str; 9] = [
    "--annotate",
    "--delete",
    "--force",
    "--sign",
    "-a",
    "-d",
    "-f",
    "-m",
    "-s",
];
const TAG_LISTINGS: [&str; 12] = [
    "--contains",
    "--format",
    "--list",
    "--merged",
    "--no-contains",
    "--no-merged",
    "--points-at",
    "--sort",
    "--verify",
    "-l",
    "-n",
    "-v",
];
const REMOTE_EDITS: [&str; 9] = [
    "add",
    "prune",
    "remove",
    "rename",
    "rm",
    "set-branches",
    "set-head",
    "set-url",
    "update",
];

fn flag(argument: &str) -> &str {
    let name = argument.split('=').next().unwrap_or(argument);
    if name.starts_with("-n") { "-n" } else { name }
}

/// Whether short options hold `-n`, alone or as in `-dn`.
fn short_dry_run(argument: &str) -> bool {
    let letters = argument
        .strip_prefix('-')
        .filter(|letters| letters.chars().all(char::is_alphabetic));
    letters.is_some_and(|letters| letters.contains('n'))
}

pub fn uses_index(command: &str) -> bool {
    INDEX.contains(&command)
}

fn operands<'a>(rest: &'a [Option<String>], valued: &[&str]) -> Vec<Option<&'a str>> {
    let mut found = Vec::new();
    let mut skip = false;
    for argument in rest.iter().map(Option::as_deref) {
        let value = std::mem::replace(&mut skip, argument.is_some_and(|text| valued.contains(&text)));
        if !value && !argument.is_some_and(|text| text.len() > 1 && text.starts_with('-')) {
            found.push(argument);
        }
    }
    found
}

fn config_writes(rest: &[Option<String>], has: impl Fn(&[&str]) -> bool) -> bool {
    let found = operands(rest, &CONFIG_VALUED);
    let first = found.first().copied().flatten();
    !has(&CONFIG_ELSEWHERE)
        && !has(&CONFIG_READS)
        && !matches!(first, Some("get" | "list"))
        && (has(&CONFIG_EDITS) || found.len() > 1)
}

pub fn writes(command: &str, rest: &[Option<String>]) -> bool {
    let has = |flags: &[&str]| rest.iter().flatten().any(|argument| flags.contains(&flag(argument)));
    let found = operands(rest, &[]);
    let first = found.first().copied().flatten();
    let dry = has(&["--dry-run"])
        || (DRY_RUN_SHORT.contains(&command) && rest.iter().flatten().any(|argument| short_dry_run(argument)))
        || (command == "apply" && has(&APPLY_CHECKS));
    match command {
        "notes" | "remote" | "worktree" if first == Some("prune") && has(&["--dry-run", "-n"]) => false,
        "config" => config_writes(rest, has),
        "init" => !(has(&["--bare"]) && names_a_folder(command, rest)),
        "branch" => has(&BRANCH_EDITS) || (!has(&BRANCH_LISTINGS) && !found.is_empty()),
        "tag" => has(&TAG_EDITS) || (!has(&TAG_LISTINGS) && !found.is_empty()),
        "remote" => first.is_some_and(|edit| REMOTE_EDITS.contains(&edit)),
        "stash" => !matches!(first, Some("list" | "show")),
        "worktree" => !matches!(first, Some("list")),
        "symbolic-ref" => found.len() > 1 || has(&["--delete", "-d"]),
        "replace" => !has(&["--list", "-l"]) && !operands(rest, &["--format"]).is_empty(),
        "notes" => matches!(first, Some("add" | "append" | "copy" | "prune" | "remove")),
        "reflog" => matches!(first, Some("delete" | "expire")),
        "submodule" => matches!(first, Some("add" | "deinit" | "init" | "sync" | "update")),
        _ => !dry && ALWAYS.contains(&command),
    }
}

/// Whether `init` names the folder to create, which it does in place of the current one. With `--bare`, git then puts
/// that folder in place of an inherited `GIT_DIR`.
pub fn names_a_folder(command: &str, rest: &[Option<String>]) -> bool {
    command == "init" && !operands(rest, &["--initial-branch", "--object-format", "--template", "-b"]).is_empty()
}
