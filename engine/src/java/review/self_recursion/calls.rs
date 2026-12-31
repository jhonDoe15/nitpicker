//! The calls between the methods of a file.
use super::graph::Edge;
use super::{overloads, receivers};
use crate::java::review::source::{At, Source};
use rustc_hash::FxHashMap;
use std::collections::HashSet;

pub struct Call {
    pub index: At,
    /// The method that calls, by its place in the file.
    pub source: usize,
    pub target: usize,
    /// Whether it stands in the body itself, on no other object.
    pub plain: bool,
}

impl Edge for Call {
    fn ends(&self) -> (usize, usize) {
        (self.source, self.target)
    }
}

fn defers(name: &str) -> bool {
    matches!(
        name,
        "schedule"
            | "submit"
            | "execute"
            | "invokeLater"
            | "runLater"
            | "runAsync"
            | "supplyAsync"
            | "scheduleAtFixedRate"
            | "scheduleWithFixedDelay"
            | "addListener"
            | "addEventListener"
            | "addShutdownHook"
            | "postDelayed"
            | "subscribe"
            | "setTimeout"
    )
}

fn is_deferred(source: &Source, index: At) -> bool {
    source
        .openers(index)
        .any(|open| source.text(open) == "(" && defers(source.text(open - 1)))
}

fn is_no_callee(before: &str) -> bool {
    matches!(
        before,
        "new" | "fun" | "this" | "super" | "if" | "for" | "while" | "when" | "switch"
    )
}

/// Whether a call stays in the object or the class of its method.
fn is_own(source: &Source, index: At, caller: usize) -> bool {
    if source.text(index - 1) != "." {
        return true;
    }
    if source.text(index - 2) == "this" {
        return source.text(index - 3) != ".";
    }
    receivers::is_same_class(source, index, caller)
}

fn is_plain(source: &Source, index: At, caller: usize) -> bool {
    let own = source.text(index - 1) != "." || source.text(index - 2) == "this";
    own && source.opener(index) == source.frames[caller].body.from - 1
}

pub fn find(source: &Source) -> Vec<Call> {
    let mut by_name: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (place, frame) in source.frames.iter().enumerate() {
        by_name.entry(frame.name).or_default().push(place);
    }
    let declared: HashSet<At> = source.frames.iter().map(|frame| frame.open).collect();
    let calls = (0..source.len()).filter_map(|index| {
        let open = index + 1;
        if source.text(open) != "(" || declared.contains(&open) {
            return None;
        }
        let named = by_name.get(source.text(index))?;
        if is_no_callee(source.text(index - 1)) || is_deferred(source, index) {
            return None;
        }
        let caller = source.frame_at(index).filter(|caller| is_own(source, index, *caller))?;
        let around = source.opener(source.frames[caller].open);
        let local: Vec<usize> = named
            .iter()
            .copied()
            .filter(|frame| source.kotlin || source.opener(source.frames[*frame].open) == around)
            .collect();
        Some(Call {
            index,
            source: caller,
            target: overloads::target(source, caller, &local, open)?,
            plain: is_plain(source, index, caller),
        })
    });
    calls.collect()
}
