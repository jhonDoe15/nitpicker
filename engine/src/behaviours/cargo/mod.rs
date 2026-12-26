#[cfg(test)]
mod cases;

use super::Answer;
use super::npm::ranges::Spans;
use super::range::{self, release};
use crate::rust::crates::{normal, stated};
use std::path::Path;

fn spans(requirement: &str) -> Option<Spans> {
    let parts = requirement.split(',').map(str::trim).map(|part| {
        let is_bare = part.starts_with(|first: char| first.is_ascii_digit()) && !part.contains('*');
        if is_bare { format!("^{part}") } else { part.to_string() }
    });
    Spans::read(&parts.collect::<Vec<String>>().join(" "))
}

fn agreed(answers: impl Iterator<Item = Answer>) -> Answer {
    let answers: Vec<Answer> = answers.collect();
    match answers.first() {
        Some(first) if answers.iter().all(|answer| answer == first) => *first,
        _ => Answer::Unknown,
    }
}

fn of_requirement(requirement: Option<&str>, locked: &[String], versions: &str) -> Answer {
    let Some(declared) = requirement.and_then(spans) else {
        return Answer::Unknown;
    };
    let behaviour = Spans::read(versions);
    let from_range = behaviour.map_or(Answer::Unknown, |behaviour| declared.answer(&behaviour));
    let of_version = |version: &String| range::answer(versions, Some(version));
    let is_accepted = |version: &&String| release(version).is_some_and(|release| declared.contains(release));
    let mut accepted = locked.iter().filter(is_accepted).peekable();
    if accepted.peek().is_some() {
        agreed(accepted.map(of_version))
    } else {
        agreed(locked.iter().map(of_version).chain([from_range]))
    }
}

pub fn answer(source_file: &Path, library: &str, versions: &str) -> Answer {
    let Some(stated) = stated(&normal(source_file), library).filter(|stated| !stated.elsewhere) else {
        return Answer::Unknown;
    };
    if stated.requirements.is_empty() {
        return agreed(
            stated
                .locked
                .iter()
                .map(|version| range::answer(versions, Some(version))),
        );
    }
    let requirements = stated.requirements.iter();
    agreed(requirements.map(|requirement| of_requirement(requirement.as_deref(), &stated.locked, versions)))
}
