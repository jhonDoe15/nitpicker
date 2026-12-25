//! `growing-commands.mts`: which commands print output that grows with the project.
use crate::typescript::rules::test_runtime::per_test::subprocess::{Subprocess, git_subcommand};
use regex::Regex;
use std::sync::LazyLock;

const GIT_GROWING: [&str; 7] = ["ls-files", "ls-tree", "diff", "log", "rev-list", "status", "grep"];
const GIT_QUIET: [&str; 5] = ["--quiet", "-q", "--exit-code", "--shortstat", "--count"];
const ALWAYS_GROWING: [&str; 4] = ["find", "rg", "du", "tree"];
const INFO_FLAGS: [&str; 5] = ["--version", "-V", "--help", "-h", "--error-unmatch"];

static GIT_LIMITED_HISTORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:-[0-9]+|-n[0-9]*|--max-count(?:=[^\n\r\x{2028}\x{2029}]*)?|--max-parents(?:=[^\n\r\x{2028}\x{2029}]*)?|--no-walk)$")
        .expect("pattern")
});
static SHELL_OPERATORS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[|<>;&`]|\$\(").expect("pattern"));
static ONE_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^*?\[\]]*\.[A-Za-z0-9]+$").expect("pattern"));

/// `baseName`: the last segment of a path written with `/` or `\`.
pub fn base_name(command: &str) -> &str {
    command.rsplit(['/', '\\']).next().unwrap_or(command)
}

/// `/^-[a-zA-Z]+$/u`.
fn is_short_flag(token: &str) -> bool {
    token
        .strip_prefix('-')
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|character| character.is_ascii_alphabetic()))
}

fn bounded(name: &str, tokens: &[String]) -> bool {
    if tokens.iter().any(|token| INFO_FLAGS.contains(&token.as_str())) {
        return true;
    }
    if let Some(pathspec) = tokens
        .iter()
        .position(|token| token == "--")
        .filter(|pathspec| tokens.len() > pathspec + 1)
    {
        return tokens[pathspec + 1..].iter().all(|token| ONE_FILE.is_match(token));
    }
    if name == "du" {
        return tokens
            .iter()
            .any(|token| token == "--summarize" || (is_short_flag(token) && token.contains('s')));
    }
    let depth = tokens.iter().position(|token| token == "-maxdepth");
    name == "find" && depth.is_some_and(|depth| tokens.get(depth + 1).is_some_and(|next| next == "0"))
}

fn git_grows(tokens: &[String]) -> bool {
    let Some(subcommand) = git_subcommand(tokens).filter(|subcommand| GIT_GROWING.contains(subcommand)) else {
        return false;
    };
    if tokens.iter().any(|token| GIT_QUIET.contains(&token.as_str())) {
        return false;
    }
    if subcommand == "ls-tree" && !tokens.iter().any(|token| is_short_flag(token) && token.contains('r')) {
        return false;
    }
    let history = subcommand == "log" || subcommand == "rev-list";
    !(history && tokens.iter().any(|token| GIT_LIMITED_HISTORY.is_match(token)))
}

fn command_grows(name: &str, tokens: &[String]) -> bool {
    if name == "git" {
        return git_grows(tokens);
    }
    if ALWAYS_GROWING.contains(&name) {
        return !tokens.iter().any(|token| token == "-q" || token == "--quiet");
    }
    if name == "ls" || name == "grep" {
        return tokens
            .iter()
            .any(|token| token == "--recursive" || (is_short_flag(token) && token.contains(['r', 'R'])));
    }
    name == "npm" && tokens.first().is_some_and(|first| first == "ls" || first == "list")
}

/// `growingCommand`.
pub fn growing_command(subprocess: &Subprocess, shell_text: Option<&str>) -> bool {
    let Some(command) = subprocess.command.as_deref() else {
        return false;
    };
    if shell_text.is_some_and(|text| SHELL_OPERATORS.is_match(text)) {
        return false;
    }
    let name = base_name(command);
    !bounded(name, &subprocess.tokens) && command_grows(name, &subprocess.tokens)
}
