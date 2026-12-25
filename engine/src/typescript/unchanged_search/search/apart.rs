//! Whether one run of a function can get to two places of it.
use crate::typescript::unchanged_search::code::{Id, Kind, Module};

/// The function surely ends once this has run.
fn ends(code: &Module, id: Id) -> bool {
    match code.kind(id) {
        Kind::Return(_) | Kind::Throw(_) => true,
        Kind::List(all) => all.iter().any(|one| ends(code, *one)),
        Kind::If { yes, no: Some(no), .. } => ends(code, *yes) && ends(code, *no),
        _ => false,
    }
}

/// Whether the function ends after the first place, before it gets out of `outer`.
fn ends_within(code: &Module, first: Id, outer: Id) -> bool {
    let mut at = first;
    code.above(first).take_while(|above| *above != outer).any(|above| {
        let later = match code.kind(above) {
            Kind::List(all) => all
                .iter()
                .skip_while(|one| **one != at)
                .skip(1)
                .any(|one| ends(code, *one)),
            _ => ends(code, above),
        };
        at = above;
        later
    })
}

/// No run gets to both places: they are in two branches, or the function ends in between.
pub fn are_apart(code: &Module, one: Id, other: Id) -> bool {
    let (first, second) = if code.nodes[one].start <= code.nodes[other].start {
        (one, other)
    } else {
        (other, one)
    };
    let Some(common) = code.above(first).find(|above| code.holds(*above, second)) else {
        return false;
    };
    let holds = |id: Id, inner: Id| code.holds(id, inner);
    let split = |yes: Id, no: Id| holds(yes, first) && holds(no, second);
    match code.kind(common) {
        Kind::If { yes, no: Some(no), .. } => split(*yes, *no),
        Kind::Choice { yes, no, .. } => split(*yes, *no),
        Kind::Switch { cases, .. } => {
            let case = |inner: Id| {
                cases
                    .iter()
                    .find(|(_, body)| holds(*body, inner))
                    .map(|(_, body)| *body)
            };
            matches!((case(first), case(second)), (Some(one), Some(other)) if one != other)
                && ends_within(code, first, common)
        }
        _ => ends_within(code, first, common),
    }
}
