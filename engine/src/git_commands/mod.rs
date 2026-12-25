//! What the rules on git run in another folder with the caller's environment share (#5239, #5416): which git commands
//! change a repository, whether a command moves to another folder, and which files already handle git's variables. The
//! ESLint rule carries the same tables.
mod helpers;
mod writes;

pub use helpers::{Helpers, Word, alternatives, filled};

use regex::Regex;
use std::sync::LazyLock;
use writes::{names_a_folder, uses_index, writes};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Writes,
    /// The subcommand is a value the file does not spell out.
    Unknown,
    Reads,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GitCommand {
    pub verdict: Verdict,
    /// Whether the command names another folder itself, with `-C` or as the operand of `init`.
    pub moved: bool,
}

const VALUE_OPTIONS: [&str; 4] = ["--git-dir", "--work-tree", "-C", "-c"];
const SEPARATORS: [&str; 5] = ["&", "&&", ";", "|", "||"];
static SHELL_WORDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d*[<>]+&?\s*\S+|&&|\|\||[;|&]|[^\s;|&<>]+").expect("regex"));
static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w+=").expect("regex"));
static NAMES_GIT_VARIABLES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"GIT_(DIR|INDEX_FILE|WORK_TREE|COMMON_DIR)\b|local-env-vars|["'`^/]GIT_["'`/)]"#).expect("regex")
});
const CLEANING: &str = concat!(
    r"\b(?i:assert|clean|clear|remove|sanitize|scrub|strip|unset|without)\w*",
    r"(?i:git_?env(ironment)?(_?(isolated|unset|variables|vars))?)",
);
static CLEANING_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"{CLEANING}\(")).expect("regex"));
static CLEANING_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{CLEANING}$")).expect("regex"));

/// Whether the text names the variables that tell git which repository to use.
pub fn names_git_variables(text: &str) -> bool {
    NAMES_GIT_VARIABLES.is_match(text)
}

/// Whether a function is named after cleaning or checking git's variables, such as `scrub_git_env`.
pub fn is_cleaning_name(name: &str) -> bool {
    CLEANING_NAME.is_match(name)
}

/// Whether the text names git's variables or calls a function named after cleaning them, so it is taken to handle them.
pub fn handles_git_variables(text: &str) -> bool {
    names_git_variables(text) || CLEANING_CALL.is_match(text)
}

/// Whether a program is git, by its name or its path.
pub fn is_git(program: &str) -> bool {
    program == "git" || program.ends_with("/git")
}

/// The command of git's own arguments, `None` for one the file does not spell out. `--git-dir` takes the place of an
/// inherited `GIT_DIR`, so only commands that write the index, which `GIT_INDEX_FILE` moves, still count with it.
pub fn classify(words: &[Option<String>]) -> GitCommand {
    let mut index = 0;
    let mut moved = false;
    let mut own_repository = false;
    while let Some(Some(word)) = words.get(index) {
        if !word.starts_with('-') {
            let rest = &words[index + 1..];
            let changes = writes(word, rest) && (!own_repository || uses_index(word));
            let verdict = if changes { Verdict::Writes } else { Verdict::Reads };
            return GitCommand {
                verdict,
                moved: moved || names_a_folder(word, rest),
            };
        }
        moved |= word == "-C" && words.get(index + 1).is_none_or(|folder| folder.as_deref() != Some("."));
        own_repository |= word.starts_with("--git-dir");
        index += if VALUE_OPTIONS.contains(&word.as_str()) { 2 } else { 1 };
    }
    let verdict = if index < words.len() {
        Verdict::Unknown
    } else {
        Verdict::Reads
    };
    GitCommand { verdict, moved }
}

/// The git commands of a shell line: whether any writes, and whether a writing one runs in another folder.
pub fn of_line(line: &str) -> Option<GitCommand> {
    let words: Vec<&str> = SHELL_WORDS
        .find_iter(line)
        .map(|word| word.as_str())
        .filter(|word| !word.contains(['<', '>']))
        .collect();
    let mut changed_folder = false;
    let mut found: Option<GitCommand> = None;
    for segment in words.split(|word| SEPARATORS.contains(word)) {
        let mut segment = segment.iter().skip_while(|word| ASSIGNMENT.is_match(word));
        match segment.next() {
            Some(&"cd") => changed_folder = true,
            Some(program) if is_git(program) => {
                let mut command = classify(&segment.map(|word| Some((*word).to_string())).collect::<Vec<_>>());
                command.moved |= changed_folder;
                found = Some(match found {
                    Some(earlier) if earlier.verdict == Verdict::Writes && command.verdict != Verdict::Writes => {
                        earlier
                    }
                    Some(earlier) if earlier.verdict == command.verdict => GitCommand {
                        moved: earlier.moved || command.moved,
                        ..command
                    },
                    _ => command,
                });
            }
            _ => {}
        }
    }
    found
}

/// The git command a program and its arguments run: git itself, or a shell given a line with `-c`.
fn of_program(words: &[Option<String>]) -> Option<GitCommand> {
    match words.split_first()? {
        (Some(program), rest) if is_git(program) => Some(classify(rest)),
        (Some(program), [Some(option), Some(line), ..]) if ["sh", "bash"].contains(&program.as_str()) => {
            (option == "-c").then(|| of_line(line)).flatten()
        }
        _ => None,
    }
}

/// Whether one of the command lines a call may run changes a repository in another folder. `directory` says whether
/// the call itself sets another folder, `temporary` whether the file makes temporary folders, which is what makes a
/// command that the file never spells out count.
pub fn changes_elsewhere(lines: &[Vec<Option<String>>], directory: bool, temporary: bool) -> bool {
    let commands: Vec<GitCommand> = lines
        .iter()
        .filter_map(|words| of_program(words))
        .filter(|command| directory || command.moved)
        .collect();
    let unknown = !commands.is_empty() && commands.iter().all(|command| command.verdict == Verdict::Unknown);
    commands.iter().any(|command| command.verdict == Verdict::Writes) || (temporary && unknown)
}

#[cfg(test)]
mod tests;
