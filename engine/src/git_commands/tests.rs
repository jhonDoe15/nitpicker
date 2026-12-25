use super::{Verdict, changes_elsewhere, classify, handles_git_variables, of_line};

fn words(line: &str) -> Vec<Option<String>> {
    line.split(' ')
        .map(|word| (word != "?").then(|| word.to_string()))
        .collect()
}

#[test]
fn a_command_writes_reads_or_is_not_spelled_out() {
    for line in [
        "init",
        "init --bare",
        "init x",
        "-c a.b=c commit -m x",
        "config user.name a",
        "config core.commentChar -",
        "branch new",
        "worktree add x",
        "-C ? tag v1",
    ] {
        assert_eq!(classify(&words(line)).verdict, Verdict::Writes, "{line}");
    }
    for line in [
        "status",
        "config user.name",
        "branch --show-current",
        "clone a b",
        "init --bare x",
        "push --dry-run",
        "--version",
    ] {
        assert_eq!(classify(&words(line)).verdict, Verdict::Reads, "{line}");
    }
    assert_eq!(classify(&words("-c a.b=c ?")).verdict, Verdict::Unknown);
}

#[test]
fn a_shell_line_moves_with_cd() {
    let command = of_line("cd /x && git init >/dev/null").expect("git");
    assert!(command.moved && command.verdict == Verdict::Writes);
    assert_eq!(of_line("echo git init"), None);
}

#[test]
fn a_command_nothing_spells_out_counts_only_next_to_temporary_folders() {
    assert!(changes_elsewhere(&[words("git ?")], true, true));
    assert!(!changes_elsewhere(&[words("git ?")], true, false));
    assert!(!changes_elsewhere(&[words("git ?"), words("git log")], true, true));
    assert!(changes_elsewhere(&[words("git log"), words("git add .")], true, false));
    assert!(!changes_elsewhere(&[words("git add .")], false, true));
    assert!(!changes_elsewhere(&[words("hg init")], true, true));
}

#[test]
fn identity_and_config_variables_do_not_handle_the_repository_ones() {
    assert!(handles_git_variables("env.remove(\"GIT_DIR\")"));
    assert!(handles_git_variables("name.startsWith(\"GIT_\")"));
    assert!(!handles_git_variables("env.put(\"GIT_AUTHOR_NAME\", \"a\")"));
    assert!(!handles_git_variables("env.put(\"GIT_CONFIG_GLOBAL\", \"/dev/null\")"));
}

#[test]
fn a_function_named_after_cleaning_or_checking_the_variables_handles_them() {
    for call in [
        "assert_git_env_isolated();",
        "scrubGitEnvironment(env)",
        "remove_git_env(&mut cmd)",
    ] {
        assert!(handles_git_variables(call), "{call}");
    }
    for call in [
        "apply_isolated_git_environment(&mut cmd)",
        "git_env(&mut cmd)",
        "// clean git env",
    ] {
        assert!(!handles_git_variables(call), "{call}");
    }
}

#[test]
fn git_may_be_named_by_its_path() {
    assert!(changes_elsewhere(&[words("/usr/bin/git init")], true, false));
    assert!(!changes_elsewhere(&[words("/usr/bin/hgit init")], true, false));
}

#[test]
fn the_rarer_writing_commands_are_told_from_their_listings() {
    for line in [
        "branch --unset-upstream",
        "checkout-index -a",
        "notes prune",
        "remote set-branches origin x",
        "remote set-head origin -a",
        "remote update",
        "replace a b",
        "replace -d a",
        "submodule deinit x",
        "submodule init",
        "submodule sync",
        "symbolic-ref -d HEAD",
        "worktree prune",
    ] {
        assert_eq!(classify(&words(line)).verdict, Verdict::Writes, "{line}");
    }
    for line in [
        "notes prune -n",
        "remote prune --dry-run origin",
        "replace --format long",
        "replace --list",
        "submodule status",
        "symbolic-ref HEAD",
        "worktree prune --dry-run",
    ] {
        assert_eq!(classify(&words(line)).verdict, Verdict::Reads, "{line}");
    }
}
