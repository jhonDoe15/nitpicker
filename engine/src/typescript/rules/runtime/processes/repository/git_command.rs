//! The git command a child process call runs: its subcommand and operands, and whether `-C` moves it.
use super::writes::writes;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::child_heaps::child_calls::static_text;
use crate::typescript::rules::support::view::Node;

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

const VALUE_OPTIONS: [&str; 2] = ["-C", "-c"];
const SEPARATORS: [&str; 4] = ["&&", "||", ";", "|"];

fn classify(words: &[Option<String>]) -> GitCommand {
    let mut index = 0;
    let mut moved = false;
    while let Some(Some(word)) = words.get(index) {
        if !word.starts_with('-') {
            let verdict = if writes(word, &words[index + 1..]) { Verdict::Writes } else { Verdict::Reads };
            return GitCommand { verdict, moved };
        }
        moved |= word == "-C";
        index += if VALUE_OPTIONS.contains(&word.as_str()) { 2 } else { 1 };
    }
    let verdict = if index < words.len() { Verdict::Unknown } else { Verdict::Reads };
    GitCommand { verdict, moved }
}

/// The git commands of a shell line, the strongest one first.
pub fn of_line(line: &str) -> Option<GitCommand> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let found = words.split(|word| SEPARATORS.contains(word)).filter_map(|segment| {
        let (program, rest) = segment.split_first()?;
        (*program == "git").then(|| classify(&rest.iter().map(|word| Some((*word).to_string())).collect::<Vec<_>>()))
    });
    let mut moved = false;
    let mut verdict = None;
    for command in found {
        moved |= command.moved;
        if verdict != Some(Verdict::Writes) {
            verdict = Some(command.verdict);
        }
    }
    verdict.map(|verdict| GitCommand { verdict, moved })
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
