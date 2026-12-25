//! refa's `ast-analysis` over the RE AST: zero length, emptiness, length ranges and structural equality, each for an
//! element, a concatenation or a list of alternatives, as refa answers them.
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `isZeroLength`.
pub fn zero_length(element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => alternatives.iter().all(concat_zero_length),
        Element::Assertion { .. } => true,
        Element::Class { .. } | Element::Unknown { .. } => false,
        Element::Quantifier { alternatives, max, .. } => *max == 0.0 || alternatives.iter().all(concat_zero_length),
    }
}

pub fn concat_zero_length(concat: &Concat) -> bool {
    concat.elements.iter().all(zero_length)
}

/// `isEmpty` of a list of alternatives.
pub fn alternatives_empty(alternatives: &[Concat]) -> bool {
    !alternatives.is_empty() && alternatives.iter().all(concat_empty)
}

pub fn concat_empty(concat: &Concat) -> bool {
    concat.elements.iter().all(|element| match element {
        Element::Alternation { alternatives, .. } => alternatives_empty(alternatives),
        Element::Assertion { .. } => trivially_accepting(element),
        Element::Class { .. } | Element::Unknown { .. } => false,
        Element::Quantifier { alternatives, max, .. } => *max == 0.0 || alternatives_empty(alternatives),
    })
}

/// `isPotentiallyEmpty`.
pub fn potentially_empty(element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => alternatives_potentially_empty(alternatives),
        Element::Assertion { .. } => trivially_accepting(element),
        Element::Class { .. } | Element::Unknown { .. } => false,
        Element::Quantifier { alternatives, min, .. } => *min == 0.0 || alternatives_potentially_empty(alternatives),
    }
}

pub fn concat_potentially_empty(concat: &Concat) -> bool {
    concat.elements.iter().all(potentially_empty)
}

pub fn alternatives_potentially_empty(alternatives: &[Concat]) -> bool {
    alternatives.iter().any(concat_potentially_empty)
}

/// `alwaysConsumesCharacters`.
pub fn always_consumes(element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => alternatives_always_consume(alternatives),
        Element::Assertion { .. } | Element::Unknown { .. } => false,
        Element::Class { .. } => true,
        Element::Quantifier { alternatives, min, .. } => *min > 0.0 && alternatives_always_consume(alternatives),
    }
}

pub fn alternatives_always_consume(alternatives: &[Concat]) -> bool {
    alternatives
        .iter()
        .all(|concat| concat.elements.iter().any(always_consumes))
}

/// `isTriviallyAccepting` of an assertion.
pub fn trivially_accepting(element: &Element) -> bool {
    match element {
        Element::Assertion {
            alternatives,
            negate: true,
            ..
        } => alternatives.is_empty(),
        Element::Assertion { alternatives, .. } => alternatives_potentially_empty(alternatives),
        _ => false,
    }
}

/// Whether an assertion holds another assertion: `hasSomeDescendant(a, d => d !== a && d.type === "Assertion")`.
pub fn has_inner_assertion(alternatives: &[Concat]) -> bool {
    alternatives.iter().any(|concat| {
        concat.elements.iter().any(|element| match element {
            Element::Assertion { .. } => true,
            other => other.alternatives().is_some_and(|inner| has_inner_assertion(inner)),
        })
    })
}

/// `getLengthRange`, `None` for `undefined`.
pub fn length_range(element: &Element) -> Option<(f64, f64)> {
    match element {
        Element::Alternation { alternatives, .. } => alternatives_length_range(alternatives),
        Element::Assertion { .. } => Some((0.0, 0.0)),
        Element::Class { chars, .. } => (!chars.is_empty()).then_some((1.0, 1.0)),
        Element::Quantifier {
            alternatives, min, max, ..
        } => {
            if *max == 0.0 {
                return Some((0.0, 0.0));
            }
            match alternatives_length_range(alternatives) {
                None => (*min == 0.0).then_some((0.0, 0.0)),
                Some((_, 0.0)) => Some((0.0, 0.0)),
                Some((low, high)) => Some((low * min, high * max)),
            }
        }
        Element::Unknown { .. } => None,
    }
}

pub fn concat_length_range(concat: &Concat) -> Option<(f64, f64)> {
    let (mut min, mut max) = (0.0, 0.0);
    for element in &concat.elements {
        let (low, high) = length_range(element)?;
        min += low;
        max += high;
    }
    Some((min, max))
}

pub fn alternatives_length_range(alternatives: &[Concat]) -> Option<(f64, f64)> {
    let (mut min, mut max) = (f64::INFINITY, 0.0f64);
    for concat in alternatives {
        if let Some((low, high)) = concat_length_range(concat) {
            min = min.min(low);
            max = max.max(high);
        }
    }
    if min > max { None } else { Some((min, max)) }
}

/// `structurallyEqual` of two elements.
pub fn equal(one: &Element, other: &Element) -> bool {
    match (one, other) {
        (Element::Alternation { alternatives: a, .. }, Element::Alternation { alternatives: b, .. }) => {
            equal_alternatives(a, b)
        }
        (
            Element::Assertion {
                alternatives: a,
                behind,
                negate,
                ..
            },
            Element::Assertion {
                alternatives: b,
                behind: other_behind,
                negate: other_negate,
                ..
            },
        ) => behind == other_behind && negate == other_negate && equal_alternatives(a, b),
        (Element::Class { chars: a, .. }, Element::Class { chars: b, .. }) => a.ranges == b.ranges,
        (
            Element::Quantifier {
                alternatives: a,
                min,
                max,
                lazy,
                ..
            },
            Element::Quantifier {
                alternatives: b,
                min: other_min,
                max: other_max,
                lazy: other_lazy,
                ..
            },
        ) => min == other_min && max == other_max && lazy == other_lazy && equal_alternatives(a, b),
        (Element::Unknown { id: a, .. }, Element::Unknown { id: b, .. }) => a == b,
        _ => false,
    }
}

pub fn equal_concat(one: &Concat, other: &Concat) -> bool {
    one.elements.len() == other.elements.len() && one.elements.iter().zip(&other.elements).all(|(a, b)| equal(a, b))
}

pub fn equal_alternatives(one: &[Concat], other: &[Concat]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| equal_concat(a, b))
}

/// `structurallyEqualToQuantifiedElement(quant, element)` for an element.
pub fn equal_to_quantified(quantified: &[Concat], element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => equal_alternatives(quantified, alternatives),
        other => match quantified {
            [single] if single.elements.len() == 1 => equal(&single.elements[0], other),
            _ => false,
        },
    }
}

/// `countNodes` of an element.
pub fn count_nodes(element: &Element) -> usize {
    match element.alternatives() {
        None => 1,
        Some(alternatives) => {
            alternatives
                .iter()
                .map(|concat| concat.elements.iter().map(count_nodes).sum::<usize>() + 1)
                .sum::<usize>()
                + 1
        }
    }
}

/// `getMaxDepth` of an element.
pub fn max_depth(element: &Element) -> usize {
    match element.alternatives() {
        None => 1,
        Some(alternatives) => {
            alternatives
                .iter()
                .map(|concat| concat.elements.iter().map(max_depth).max().unwrap_or(0) + 1)
                .max()
                .unwrap_or(0)
                + 1
        }
    }
}
