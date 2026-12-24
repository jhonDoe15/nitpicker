//! The git command a child process call runs: its subcommand and operands, and whether `-C` moves it.
use super::writes::{names_a_folder, writes};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::child_heaps::child_calls::static_text;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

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

fn classify(words: &[Option<String>]) -> GitCommand {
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

/// The git command of an argument list, when the list is written out or stands for a constant one.
pub fn of_list<'v>(env: Env<'_, '_, 'v>, list: Option<Node<'v>>) -> GitCommand {
    let resolved = env.resolve_constant(list).filter(|list| list.is("ArrayExpression"));
    let Some(list) = resolved else { return GitCommand { verdict: Verdict::Unknown, moved: false } };
    let words: Vec<Option<String>> = list
        .nodes("elements")
        .into_iter()
        .map(|element| static_text(env, Some(element)))
        .collect();
    classify(&words)
}
