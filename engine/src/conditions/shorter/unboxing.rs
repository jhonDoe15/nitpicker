//! A check for null that keeps a later comparison from failing: `count != null && count > 3` in Java.
use crate::typescript::rules::logic_terms::{Term, key};
use crate::typescript::rules::shorter_logic::skeleton::Leaf;
use std::rc::Rc;

/// The name and the literal that the term compares.
fn operands_of(term: &Term) -> Option<(&Term, &Term)> {
    let side = |kind: &str| term.children.iter().take(2).find(|side| side.kind == kind);
    Some((side("name")?, side("literal")?))
}

fn null_checked(term: &Term) -> Option<String> {
    let (name, literal) = operands_of(term).filter(|_| term.is_equality())?;
    literal.is_literal("null").then(|| key(name))
}

/// The name whose value the term reads as a number or truth value.
fn unboxed(term: &Term) -> Option<String> {
    let (name, literal) = operands_of(term).filter(|_| term.is_equality() || term.is_comparison())?;
    let is_text = literal.value().is_some_and(|value| value.starts_with('"'));
    (!literal.is_literal("null") && !is_text).then(|| key(name))
}

pub fn is_unboxing_guard(leaf: &Leaf, leaves: &[Rc<Leaf>]) -> bool {
    null_checked(&leaf.term).is_some_and(|checked| {
        leaves
            .iter()
            .any(|other| unboxed(&other.term).as_ref() == Some(&checked))
    })
}
