//! refa's `factorOut` with order ignored: common prefixes and suffixes, quantified prefix characters, alternatives a
//! nested group repeats, and leading assertions move out of the alternatives.
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::transform::Ctx;
use crate::typescript::rules::regexp::automata::transform::analysis::{equal, equal_concat};
use crate::typescript::rules::regexp::automata::transform::util::{first_index, in_range, position};
use crate::typescript::rules::regexp::automata::tree::{Concat, Element, Span};

/// `factorOut`'s `onParent`.
pub fn factor_out(alternatives: &mut Vec<Concat>, source: Span, ctx: &mut Ctx) -> Result<(), Fail> {
    if alternatives.len() < 2 {
        return Ok(());
    }
    if common_ends(alternatives, source) {
        ctx.signal();
        return Ok(());
    }
    for backward in [false, true] {
        if quantified_character(alternatives, backward)? {
            ctx.signal();
        }
    }
    if alternatives.len() >= 3 {
        for backward in [false, true] {
            group(alternatives, backward, ctx);
        }
    }
    for backward in [false, true] {
        assertion(alternatives, backward, ctx);
    }
    Ok(())
}

fn common_ends(alternatives: &mut Vec<Concat>, source: Span) -> bool {
    let mut shortest = 0;
    for (index, concat) in alternatives.iter().enumerate() {
        if concat.elements.len() < alternatives[shortest].elements.len() {
            shortest = index;
        }
    }
    let elements = &alternatives[shortest].elements;
    let mut prefix = 0;
    while prefix < elements.len()
        && alternatives
            .iter()
            .all(|concat| equal(&elements[prefix], &concat.elements[prefix]))
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < elements.len() - prefix
        && alternatives.iter().all(|concat| {
            equal(
                &elements[elements.len() - 1 - suffix],
                &concat.elements[concat.elements.len() - 1 - suffix],
            )
        })
    {
        suffix += 1;
    }
    if prefix == 0 && suffix == 0 {
        return false;
    }
    let before: Vec<Element> = elements[..prefix].to_vec();
    let after: Vec<Element> = elements[elements.len() - suffix..].to_vec();
    let mut rest = std::mem::take(alternatives);
    for concat in &mut rest {
        concat.elements.drain(..prefix);
        let len = concat.elements.len();
        concat.elements.drain(len - suffix..);
    }
    let mut joined = before;
    joined.push(Element::Alternation {
        alternatives: rest,
        source,
    });
    joined.extend(after);
    alternatives.push(Concat {
        elements: joined,
        source,
    });
    true
}

struct Prefix {
    char: CharSet,
    constant: f64,
    star: bool,
}

fn first_at(concat: &Concat, backward: bool) -> usize {
    if backward { concat.elements.len() - 1 } else { 0 }
}

fn concat_prefix(concat: &Concat, backward: bool) -> Option<Prefix> {
    if concat.elements.is_empty() {
        return None;
    }
    match &concat.elements[first_at(concat, backward)] {
        Element::Class { chars, .. } => Some(Prefix {
            char: chars.clone(),
            constant: 1.0,
            star: false,
        }),
        Element::Quantifier {
            alternatives, min, max, ..
        } => match alternatives.as_slice() {
            [single] => match single.elements.as_slice() {
                [Element::Class { chars, .. }] => Some(Prefix {
                    char: chars.clone(),
                    constant: *min,
                    star: *max == f64::INFINITY,
                }),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

fn joined(one: Option<Prefix>, other: Option<Prefix>) -> Option<Prefix> {
    let (one, other) = (one?, other?);
    if one.char.ranges != other.char.ranges {
        return None;
    }
    let constant = one.constant.min(other.constant);
    let star = one.star && other.star;
    (star || constant > 0.0).then_some(Prefix {
        char: one.char,
        constant,
        star,
    })
}

fn quantified_character(alternatives: &mut Vec<Concat>, backward: bool) -> Result<bool, Fail> {
    let Some((first, rest)) = alternatives.split_first() else {
        return Ok(false);
    };
    let mut prefix = concat_prefix(first, backward);
    for concat in rest {
        if prefix.is_none() {
            break;
        }
        prefix = joined(prefix, concat_prefix(concat, backward));
    }
    let Some(prefix) = prefix.filter(|prefix| prefix.constant > 0.0 || prefix.star) else {
        return Ok(false);
    };
    for concat in alternatives.iter_mut() {
        subtract(concat, &prefix, backward)?;
    }
    let class = Element::Class {
        chars: prefix.char.clone(),
        source: (0, 0),
    };
    let char = if prefix.star || prefix.constant != 1.0 {
        let max = if prefix.star { f64::INFINITY } else { prefix.constant };
        let inner = vec![Concat {
            elements: vec![class],
            source: (0, 0),
        }];
        Element::Quantifier {
            alternatives: inner,
            min: prefix.constant,
            max,
            lazy: false,
            source: (0, 0),
        }
    } else {
        class
    };
    let rest = Element::Alternation {
        alternatives: std::mem::take(alternatives),
        source: (0, 0),
    };
    let elements = if backward { vec![rest, char] } else { vec![char, rest] };
    alternatives.push(Concat {
        elements,
        source: (0, 0),
    });
    Ok(true)
}

fn subtract(concat: &mut Concat, prefix: &Prefix, backward: bool) -> Result<(), Fail> {
    let at = first_at(concat, backward);
    match &mut concat.elements[at] {
        Element::Class { .. } => {
            if prefix.star || prefix.constant != 1.0 {
                return Err(Fail::Thrown);
            }
            concat.elements.remove(at);
        }
        Element::Quantifier {
            alternatives, min, max, ..
        } => {
            if prefix.constant > *min || (prefix.star && *max != f64::INFINITY) {
                return Err(Fail::Thrown);
            }
            *min -= prefix.constant;
            *max = if prefix.star { *min } else { *max - prefix.constant };
            if *max == 0.0 {
                concat.elements.remove(at);
            } else if *min == 1.0 && *max == 1.0 {
                let single = alternatives[0].elements.remove(0);
                concat.elements[at] = single;
            }
        }
        _ => {}
    }
    Ok(())
}

fn assertion(alternatives: &mut Vec<Concat>, backward: bool, ctx: &mut Ctx) {
    if alternatives.len() < 2 {
        return;
    }
    let first = first_index(backward);
    let mut index = 0;
    while index < alternatives.len() {
        let concat = &alternatives[index];
        let Some(leading) = in_range(concat.elements.len(), first)
            .then(|| &concat.elements[position(concat.elements.len(), first)])
            .filter(|element| matches!(element, Element::Assertion { .. }))
        else {
            index += 1;
            continue;
        };
        let mut same = 0;
        for other in &alternatives[index + 1..] {
            if !other.elements.is_empty() && equal(leading, &other.elements[position(other.elements.len(), first)]) {
                same += 1;
            } else {
                break;
            }
        }
        if same > 0 {
            ctx.signal();
            let source = concat.source;
            let mut taken = Vec::new();
            for concat in &mut alternatives[index..=index + same] {
                let at = position(concat.elements.len(), first);
                taken.push(concat.elements.remove(at));
            }
            let leading = taken.swap_remove(0);
            let old: Vec<Concat> = alternatives.splice(index..=index + same, std::iter::empty()).collect();
            let prefix = Element::Alternation {
                alternatives: old,
                source,
            };
            let elements = if backward {
                vec![prefix, leading]
            } else {
                vec![leading, prefix]
            };
            alternatives.insert(index, Concat { elements, source });
        }
        index += 1;
    }
}

fn group(alternatives: &mut Vec<Concat>, backward: bool, ctx: &mut Ctx) {
    let first = first_index(backward);
    let mut index = 0;
    while index < alternatives.len() {
        let concat = &alternatives[index];
        if concat.elements.len() < 2 {
            index += 1;
            continue;
        }
        let at = position(concat.elements.len(), first);
        let Element::Alternation {
            alternatives: candidate,
            ..
        } = &concat.elements[at]
        else {
            index += 1;
            continue;
        };
        if candidate.len() < 2 || alternatives.len() < candidate.len() + 1 {
            index += 1;
            continue;
        }
        let mut matched: Vec<usize> = Vec::new();
        for inner in candidate {
            let Some(found) = alternatives.iter().position(|other| equal_concat(inner, other)) else {
                break;
            };
            if !matched.contains(&found) {
                matched.push(found);
            }
        }
        if matched.len() != candidate.len() {
            index += 1;
            continue;
        }
        ctx.signal();
        let source = concat.source;
        let mut keep_index = index;
        let mut position_now = 0;
        let mut kept = Vec::new();
        for (at_now, other) in std::mem::take(alternatives).into_iter().enumerate() {
            if matched.contains(&at_now) {
                continue;
            }
            if at_now == index {
                keep_index = position_now;
            }
            position_now += 1;
            kept.push(other);
        }
        *alternatives = kept;
        let alt = &mut alternatives[keep_index];
        let candidate = alt.elements.remove(at);
        let rest = std::mem::replace(&mut alt.elements, vec![candidate]);
        let inner = vec![Concat { elements: rest, source }];
        let quantifier = Element::Quantifier {
            alternatives: inner,
            min: 0.0,
            max: 1.0,
            lazy: false,
            source,
        };
        if backward {
            alt.elements.insert(0, quantifier);
        } else {
            alt.elements.push(quantifier);
        }
        index += 1;
    }
}
