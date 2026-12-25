//! `isEqualNodes` of the plugin: whether two nodes are written alike, alternatives of groups and lookarounds in any
//! order, characters compared by the sets they accept.
use super::super::super::analysis::cache::Analysis;
use super::super::super::ast::{Id, Kind, Look, Pattern};

fn units<'p>(pattern: &'p Pattern, id: Id) -> &'p [u16] {
    let node = pattern.node(id);
    &pattern.units[node.start as usize..node.end as usize]
}

fn is_char(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Character | Kind::CharacterClass | Kind::CharacterClassRange | Kind::CharacterSet(_)
    )
}

/// `isEqualChar`.
fn equal_char(analysis: &Analysis, a: Id, b: Id) -> bool {
    let pattern = analysis.pattern;
    let (one, other) = (pattern.node(a), pattern.node(b));
    match (one.kind, other.kind) {
        (Kind::Character, Kind::Character) if one.value == other.value => return true,
        (Kind::Character, Kind::CharacterSet(_)) | (Kind::CharacterSet(_), Kind::Character) => return false,
        (Kind::CharacterSet(_), Kind::CharacterSet(_)) => return units(pattern, a) == units(pattern, b),
        (Kind::CharacterClassRange, Kind::CharacterClassRange) => {
            let value = |range: &super::super::super::ast::Node, at: usize| pattern.node(range.children[at]).value;
            return value(one, 0) == value(other, 0) && value(one, 1) == value(other, 1);
        }
        _ => {}
    }
    units(pattern, a) == units(pattern, b) || *analysis.set(a) == *analysis.set(b)
}

/// The `ref` of a backreference: its name, or the number it is written with.
fn reference(pattern: &Pattern, id: Id) -> (Option<String>, Vec<u16>) {
    let node = pattern.node(id);
    match &node.name {
        Some(name) => (Some(name.clone()), Vec::new()),
        None => {
            let digits: Vec<u16> = units(pattern, id)
                .iter()
                .copied()
                .skip(1)
                .skip_while(|unit| *unit == u16::from(b'0'))
                .collect();
            (None, digits)
        }
    }
}

/// `isEqualNodes`.
pub fn equal_nodes(analysis: &Analysis, a: Id, b: Id) -> bool {
    let pattern = analysis.pattern;
    let (one, other) = (pattern.node(a), pattern.node(b));
    if is_char(one.kind) && is_char(other.kind) {
        return equal_char(analysis, a, b);
    }
    if std::mem::discriminant(&one.kind) != std::mem::discriminant(&other.kind) {
        return false;
    }
    let special = |id: Id| {
        units(pattern, id)
            .iter()
            .any(|unit| b"(*+?[\\{|".iter().any(|byte| u16::from(*byte) == *unit))
    };
    if !special(a) && !special(b) {
        return units(pattern, a) == units(pattern, b);
    }
    let all = |one: &[Id], other: &[Id]| {
        one.len() == other.len() && one.iter().zip(other).all(|(x, y)| equal_nodes(analysis, *x, *y))
    };
    match (one.kind, other.kind) {
        (Kind::Alternative, _) | (Kind::StringAlternative, _) | (Kind::ClassSubtraction, _) => {
            all(&one.children, &other.children)
        }
        (Kind::Assertion(look), Kind::Assertion(other_look)) => match look {
            Look::Start | Look::End => look == other_look,
            Look::Word => other_look == Look::Word && one.negate == other.negate,
            Look::Lookahead | Look::Lookbehind => {
                look == other_look && one.negate == other.negate && equal_set(analysis, &one.children, &other.children)
            }
        },
        (Kind::Backreference, _) => reference(pattern, a) == reference(pattern, b),
        (Kind::CapturingGroup, _) => one.name == other.name && equal_set(analysis, &one.children, &other.children),
        (Kind::ClassIntersection | Kind::ClassStringDisjunction | Kind::Group | Kind::Pattern, _) => {
            equal_set(analysis, &one.children, &other.children)
        }
        (Kind::ExpressionCharacterClass, _) => {
            one.negate == other.negate && equal_nodes(analysis, one.children[0], other.children[0])
        }
        (Kind::Quantifier, _) => {
            one.min == other.min
                && one.max == other.max
                && one.greedy == other.greedy
                && equal_nodes(analysis, one.children[0], other.children[0])
        }
        _ => false,
    }
}

/// `isEqualSet`: each of `a` equal to a different one of `b`, taken in order.
fn equal_set(analysis: &Analysis, a: &[Id], b: &[Id]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut rest: Vec<Id> = b.to_vec();
    for one in a {
        match rest.iter().position(|other| equal_nodes(analysis, *one, *other)) {
            Some(index) => {
                rest.remove(index);
            }
            None => return false,
        }
    }
    true
}
