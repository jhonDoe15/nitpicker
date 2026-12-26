//! `iterateLogicalWords` of refa's parser: the words a finite element matches, in refa's order, each character either
//! one code point or, with case ignored, the set of a case-folding orbit. Only the first `cap` words are made.
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::chars::tables::Folding;
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

#[derive(Clone, Debug, PartialEq)]
pub enum LogicalChar {
    Char(u32),
    Set(CharSet),
}

pub type Word = Vec<LogicalChar>;

/// The most copies a repetition may be made of before the pattern is left to ESLint, where refa would build
/// arrays past what a run can hold.
const MOST_COPIES: f64 = 100_000.0;

/// `flatConcatSequences` and `concatSequences`, as far as the first `cap` combinations.
fn product<T: Clone>(lists: Vec<Vec<Vec<T>>>, cap: usize) -> Vec<Vec<T>> {
    if lists.iter().any(Vec::is_empty) {
        return Vec::new();
    }
    let mut out: Vec<Vec<T>> = vec![Vec::new()];
    for list in lists {
        let mut next = Vec::new();
        'prefixes: for prefix in &out {
            for item in &list {
                if next.len() >= cap {
                    break 'prefixes;
                }
                let mut joined = prefix.clone();
                joined.extend(item.iter().cloned());
                next.push(joined);
            }
        }
        out = next;
    }
    out
}

fn union_of(alternatives: &[Concat], cap: usize) -> Result<Vec<Vec<CharSet>>, Fail> {
    let mut out = Vec::new();
    for alternative in alternatives {
        let sets = concat_sets(alternative, cap)?;
        out.extend(sets.into_iter().take(cap.saturating_sub(out.len())));
    }
    Ok(out)
}

fn concat_sets(concat: &Concat, cap: usize) -> Result<Vec<Vec<CharSet>>, Fail> {
    let lists = concat
        .elements
        .iter()
        .map(|element| element_sets(element, cap))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(product(lists, cap))
}

fn element_sets(element: &Element, cap: usize) -> Result<Vec<Vec<CharSet>>, Fail> {
    match element {
        Element::Alternation { alternatives, .. } => union_of(alternatives, cap),
        Element::Assertion { .. } | Element::Unknown { .. } => Err(Fail::Thrown),
        Element::Class { chars, .. } => Ok(if chars.is_empty() {
            Vec::new()
        } else {
            vec![vec![chars.clone()]]
        }),
        Element::Quantifier {
            alternatives,
            min,
            max,
            lazy,
            ..
        } => {
            if max.is_infinite() {
                return Err(Fail::Thrown);
            }
            let inner = union_of(alternatives, cap)?;
            repeat(&inner, *min, *max, *lazy, cap)
        }
    }
}

fn repeat(inner: &[Vec<CharSet>], min: f64, max: f64, lazy: bool, cap: usize) -> Result<Vec<Vec<CharSet>>, Fail> {
    let mut out = Vec::new();
    let mut count = if lazy { min } else { max };
    while out.len() < cap && (if lazy { count <= max } else { count >= min }) {
        let words = if count == 0.0 || (inner.len() == 1 && inner[0].is_empty()) {
            vec![Vec::new()]
        } else if inner.is_empty() {
            Vec::new()
        } else if count > MOST_COPIES {
            return Err(Fail::Refused);
        } else {
            product(vec![inner.to_vec(); count as usize], cap)
        };
        out.extend(words.into_iter().take(cap - out.len()));
        count += if lazy { 1.0 } else { -1.0 };
    }
    Ok(out)
}

/// The characters of a set as logical characters, `charSetToLogicalChars`.
fn logical_chars(set: &CharSet, folding: Option<&Folding>, cap: usize) -> Vec<Vec<LogicalChar>> {
    let mut out = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    for code in set.chars() {
        if out.len() >= cap {
            break;
        }
        let Some(folding) = folding else {
            out.push(vec![LogicalChar::Char(code)]);
            continue;
        };
        if seen.contains(&code) {
            continue;
        }
        match folding.orbit(code) {
            Some(orbit) => {
                seen.extend_from_slice(orbit);
                out.push(vec![LogicalChar::Set(CharSet::of_chars(
                    set.max,
                    orbit.iter().copied(),
                ))]);
            }
            None => out.push(vec![LogicalChar::Char(code)]),
        }
    }
    out
}

/// What the words of the element or expression come to.
pub enum Source<'t> {
    Element(&'t Element),
    Alternatives(&'t [Concat]),
}

/// `atMostK(iterateLogicalWords(node), k)`: the words, or `Thrown` when there are more than `k` or the node is not
/// finite and plain.
pub fn at_most(source: &Source, folding: Option<&Folding>, k: usize) -> Result<Vec<Word>, Fail> {
    let cap = k + 1;
    let sets = match source {
        Source::Element(element) => element_sets(element, cap)?,
        Source::Alternatives(alternatives) => union_of(alternatives, cap)?,
    };
    let mut words: Vec<Word> = Vec::new();
    for word_set in sets {
        let lists = word_set.iter().map(|set| logical_chars(set, folding, cap)).collect();
        words.extend(product(lists, cap).into_iter().take(cap - words.len()));
        if words.len() > k {
            return Err(Fail::Thrown);
        }
    }
    Ok(words)
}
