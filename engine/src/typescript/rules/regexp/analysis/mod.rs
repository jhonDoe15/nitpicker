//! The parts of regexp-ast-analysis 0.7.1 (MIT) the structural rules ask: whether an element can or must match the
//! empty string, which way it matches, and whether a backreference can see its group's capture.
pub mod cache;
pub mod chars;
pub mod first;
pub mod lengths;
pub mod reorder;

use super::ast::{Id, Kind, Look, Pattern};

/// The flags the analysis reads.
#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub ignore_case: bool,
    pub unicode: bool,
    pub unicode_sets: bool,
    pub multiline: bool,
    pub dot_all: bool,
}

impl Flags {
    /// Whether the pattern is read as code points: the `u` or the `v` flag.
    pub fn reads_code_points(&self) -> bool {
        self.unicode || self.unicode_sets
    }

    pub fn of(flags: &str) -> Flags {
        let has = |flag: char| flags.contains(flag);
        Flags {
            ignore_case: has('i'),
            unicode: has('u'),
            unicode_sets: has('v'),
            multiline: has('m'),
            dot_all: has('s'),
        }
    }
}

/// Whether the character element matches only the empty string: `characterIsEmpty`.
fn character_is_empty(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    let node = pattern.node(id);
    match node.kind {
        Kind::CharacterClass => {
            node.unicode_sets
                && !node.negate
                && !node.children.is_empty()
                && node
                    .children
                    .iter()
                    .all(|child| character_is_empty(pattern, *child, flags))
        }
        Kind::ExpressionCharacterClass => !node.negate && character_is_empty(pattern, node.children[0], flags),
        Kind::ClassIntersection | Kind::ClassSubtraction => {
            chars::element::unicode_set(pattern, id, flags).is_some_and(|set| set.length_range() == Some((0.0, 0.0)))
        }
        Kind::ClassStringDisjunction => node
            .children
            .iter()
            .all(|child| character_is_empty(pattern, *child, flags)),
        Kind::StringAlternative => node.children.is_empty(),
        _ => false,
    }
}

/// Whether the character element can match the empty string: `characterIsPotentiallyEmpty`.
fn character_is_potentially_empty(pattern: &Pattern, id: Id) -> bool {
    let node = pattern.node(id);
    let child = |index: usize| character_is_potentially_empty(pattern, node.children[index]);
    match node.kind {
        Kind::CharacterClass => {
            node.unicode_sets
                && !node.negate
                && node
                    .children
                    .iter()
                    .any(|at| character_is_potentially_empty(pattern, *at))
        }
        Kind::ExpressionCharacterClass => !node.negate && child(0),
        Kind::ClassIntersection => child(0) && child(1),
        Kind::ClassSubtraction => child(0) && !child(1),
        Kind::ClassStringDisjunction => node
            .children
            .iter()
            .any(|at| character_is_potentially_empty(pattern, *at)),
        Kind::StringAlternative => node.children.is_empty(),
        _ => false,
    }
}

fn is_character(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Character
            | Kind::CharacterSet(_)
            | Kind::CharacterClassRange
            | Kind::CharacterClass
            | Kind::ExpressionCharacterClass
            | Kind::ClassIntersection
            | Kind::ClassSubtraction
            | Kind::ClassStringDisjunction
            | Kind::StringAlternative
    )
}

/// `isZeroLength`: every path consumes no characters.
pub fn is_zero_length(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    let node = pattern.node(id);
    match node.kind {
        Kind::Alternative => node.children.iter().all(|child| is_zero_length(pattern, *child, flags)),
        Kind::Assertion(_) => true,
        kind if is_character(kind) => character_is_empty(pattern, id, flags),
        Kind::Quantifier => node.max == 0.0 || is_zero_length(pattern, node.children[0], flags),
        Kind::Backreference => is_empty_backreference(pattern, id, flags),
        Kind::CapturingGroup | Kind::Group => {
            !node.children.is_empty() && node.children.iter().all(|child| is_zero_length(pattern, *child, flags))
        }
        _ => false,
    }
}

/// `isEmpty`: every path neither consumes nor asserts characters.
pub fn is_empty(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    let node = pattern.node(id);
    match node.kind {
        Kind::Alternative => node.children.iter().all(|child| is_empty(pattern, *child, flags)),
        Kind::Assertion(_) => false,
        Kind::Backreference => is_empty_backreference(pattern, id, flags),
        kind if is_character(kind) => character_is_empty(pattern, id, flags),
        Kind::CapturingGroup | Kind::Group => {
            !node.children.is_empty() && node.children.iter().all(|child| is_empty(pattern, *child, flags))
        }
        Kind::Quantifier => node.max == 0.0 || is_empty(pattern, node.children[0], flags),
        _ => false,
    }
}

/// `isPotentiallyEmpty` of one element: some path neither consumes nor asserts characters.
pub fn is_potentially_empty(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    if is_character(pattern.node(id).kind) {
        return character_is_potentially_empty(pattern, id);
    }
    potentially(pattern, id, id, flags, false)
}

/// `isPotentiallyEmpty` of a list of alternatives.
pub fn are_potentially_empty(pattern: &Pattern, alternatives: &[Id], flags: Flags) -> bool {
    alternatives
        .iter()
        .any(|alternative| potentially(pattern, *alternative, *alternative, flags, false))
}

/// `isPotentiallyZeroLength` of one element: some path consumes no characters.
pub fn is_potentially_zero_length(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    if is_character(pattern.node(id).kind) {
        return character_is_potentially_empty(pattern, id);
    }
    potentially(pattern, id, id, flags, true)
}

/// The shared walk of `isPotentiallyEmpty` and, with `assertions` true, `isPotentiallyZeroLength`.
fn potentially(pattern: &Pattern, id: Id, root: Id, flags: Flags, assertions: bool) -> bool {
    let node = pattern.node(id);
    match node.kind {
        Kind::Alternative => node
            .children
            .iter()
            .all(|child| potentially(pattern, *child, root, flags, assertions)),
        Kind::Assertion(_) => assertions,
        Kind::Backreference => backreference_is_potentially_empty(pattern, id, root, flags),
        Kind::Character | Kind::CharacterSet(_) | Kind::CharacterClass | Kind::ExpressionCharacterClass => {
            character_is_potentially_empty(pattern, id)
        }
        Kind::CapturingGroup | Kind::Group => node
            .children
            .iter()
            .any(|child| potentially(pattern, *child, root, flags, assertions)),
        Kind::Quantifier => node.min == 0.0 || potentially(pattern, node.children[0], root, flags, assertions),
        _ => false,
    }
}

fn backreference_is_potentially_empty(pattern: &Pattern, id: Id, root: Id, flags: Flags) -> bool {
    if is_empty_backreference(pattern, id, flags) {
        return true;
    }
    let group = pattern.node(id).resolved[0];
    if pattern.ancestors(group).any(|ancestor| ancestor == root) {
        return !is_strict_backreference(pattern, id) || potentially(pattern, group, root, flags, true);
    }
    false
}

/// `getMatchingDirection`: right to left inside the nearest lookbehind.
pub fn matches_backward(pattern: &Pattern, id: Id) -> bool {
    pattern
        .ancestors(id)
        .find_map(|ancestor| match pattern.node(ancestor).kind {
            Kind::Assertion(look) => Some(look == Look::Lookbehind),
            _ => None,
        })
        == Some(true)
}

/// `getClosestAncestor` of two nodes.
pub fn closest_ancestor(pattern: &Pattern, one: Id, other: Id) -> Id {
    let of_one: Vec<Id> = std::iter::once(one).chain(pattern.ancestors(one)).collect();
    std::iter::once(other)
        .chain(pattern.ancestors(other))
        .find(|candidate| of_one.contains(candidate))
        .unwrap_or(0)
}

/// Whether a path leads from the group to the backreference: the walk both backreference checks share. With
/// `strict`, an optional quantifier or a second alternative on the way also loses the capture.
fn reaches(pattern: &Pattern, backreference: Id, group: Id, strict: bool) -> bool {
    let mut node = group;
    loop {
        let Some(parent) = pattern.parent(node) else {
            return false;
        };
        match pattern.node(parent).kind {
            Kind::Alternative => {
                let elements = pattern.children(parent);
                let index = elements.iter().position(|element| *element == node).unwrap_or(0);
                let next = if matches_backward(pattern, node) {
                    &elements[..index]
                } else {
                    &elements[index + 1..]
                };
                let on_path = |element: &Id| {
                    *element == backreference || pattern.ancestors(backreference).any(|ancestor| ancestor == *element)
                };
                if next.iter().any(on_path) {
                    return true;
                }
                let Some(holder) = pattern.parent(parent) else {
                    return false;
                };
                let held = pattern.node(holder);
                if held.kind == Kind::Pattern || (matches!(held.kind, Kind::Assertion(_)) && held.negate) {
                    return false;
                }
                if strict && held.children.len() > 1 {
                    return false;
                }
                node = holder;
            }
            Kind::Quantifier => {
                if strict && pattern.node(parent).min == 0.0 {
                    return false;
                }
                node = parent;
            }
            _ => return false,
        }
    }
}

/// `isEmptyBackreference`: the backreference always matches the empty string.
pub fn is_empty_backreference(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    let group = pattern.node(id).resolved[0];
    let closest = closest_ancestor(pattern, id, group);
    if closest == group || pattern.node(closest).kind != Kind::Alternative {
        return true;
    }
    !reaches(pattern, id, group, false) || is_zero_length(pattern, group, flags)
}

/// `isStrictBackreference`: every path to the backreference goes through its group.
pub fn is_strict_backreference(pattern: &Pattern, id: Id) -> bool {
    let group = pattern.node(id).resolved[0];
    let closest = closest_ancestor(pattern, id, group);
    if closest == group || pattern.node(closest).kind != Kind::Alternative {
        return false;
    }
    reaches(pattern, id, group, true)
}
