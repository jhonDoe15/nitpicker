//! What a test's git command does, for the rules on git run with an inherited environment: whether it changes a
//! repository and whether it acts on another folder than the current one.
mod writes;

use regex::Regex;
use std::sync::LazyLock;
use writes::{names_a_folder, writes};

/// A file that mentions git's own variables, so it is taken to handle them.
static HANDLES_GIT_VARIABLES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"GIT_(DIR|INDEX_FILE|WORK_TREE|COMMON_DIR)\b|local-env-vars|["'`^/]GIT_["'`/)]"#).expect("regex")
});

pub fn handles_git_variables(source: &str) -> bool {
    HANDLES_GIT_VARIABLES.is_match(source)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Verdict {
    Writes,
    /// The subcommand is a value the file does not spell out.
    Unknown,
    Reads,
}

pub struct GitCommand {
    pub verdict: Verdict,
    pub moved: bool,
}

const VALUE_OPTIONS: [&str; 4] = ["--git-dir", "--work-tree", "-C", "-c"];
const SEPARATORS: [&str; 5] = ["&", "&&", ";", "|", "||"];
static SHELL_WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d*[<>]+&?\s*\S+|&&|\|\||[;|&]|[^\s;|&<>]+").expect("regex"));
static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w+=").expect("regex"));

pub fn classify(words: &[Option<String>]) -> GitCommand {
    let mut index = 0;
    let mut moved = false;
    while let Some(Some(word)) = words.get(index) {
        if !word.starts_with('-') {
            let rest = &words[index + 1..];
            let verdict = if writes(word, rest) { Verdict::Writes } else { Verdict::Reads };
            return GitCommand { verdict, moved: moved || names_a_folder(word, rest) };
        }
        moved |= word == "-C";
        index += if VALUE_OPTIONS.contains(&word.as_str()) { 2 } else { 1 };
    }
    let verdict = if index < words.len() { Verdict::Unknown } else { Verdict::Reads };
    GitCommand { verdict, moved }
}

impl GitCommand {
    /// A subcommand that is not spelled out counts only where the file works in a temporary folder.
    pub fn writes_in(&self, temporary: bool) -> bool {
        match self.verdict {
            Verdict::Writes => true,
            Verdict::Unknown => temporary,
            Verdict::Reads => false,
        }
    }
}

/// The git commands of a shell line: whether any writes, and whether a writing one runs in another folder.
pub fn of_line(line: &str) -> Option<GitCommand> {
    let words: Vec<&str> =
        SHELL_WORDS.find_iter(line).map(|word| word.as_str()).filter(|word| !word.contains(['<', '>'])).collect();
    let mut changed_folder = false;
    let mut found: Option<GitCommand> = None;
    for segment in words.split(|word| SEPARATORS.contains(word)) {
        let mut segment = segment.iter().skip_while(|word| ASSIGNMENT.is_match(word));
        match segment.next() {
            Some(&"cd") => changed_folder = true,
            Some(&"git") => {
                let mut command = classify(&segment.map(|word| Some((*word).to_string())).collect::<Vec<_>>());
                command.moved |= changed_folder;
                found = Some(match found {
                    Some(earlier) if earlier.verdict == Verdict::Writes && command.verdict != Verdict::Writes => earlier,
                    Some(earlier) if earlier.verdict == command.verdict => {
                        GitCommand { moved: earlier.moved || command.moved, ..command }
                    }
                    _ => command,
                });
            }
            _ => {}
        }
    }
    found
}

