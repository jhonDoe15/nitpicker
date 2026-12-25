//! Why a message can be long, as far as the code shows it, and whether a limit keeps it short all the same.
mod header;
mod learn;
mod length;
mod limits;
mod lines;

use super::adds::Add;
use super::looks::Looks;
use super::sources::{Origin, Sources};

pub use length::Lengths;
pub use limits::is_bounded;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The data says how long it is.
    Length,
    /// A line is one JSON value, of any size.
    Lines,
    /// All of it is one JSON value.
    Whole,
}

pub fn reason(sources: &Sources, lengths: &Lengths, add: &Add, looks: &Looks) -> Option<Reason> {
    if lengths.awaits(sources, &add.place) {
        return Some(Reason::Length);
    }
    let local = add.chunk.origin == Some(Origin::Local);
    if local && looks.cut && lines::parses_lines(sources, &add.place) {
        return Some(Reason::Lines);
    }
    let http = add.chunk.origin == Some(Origin::Http);
    (looks.calls.contains(&"JSON.parse") && (http || local && looks.emptied)).then_some(Reason::Whole)
}
