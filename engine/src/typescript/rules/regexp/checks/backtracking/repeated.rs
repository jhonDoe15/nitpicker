//! `ConsumedRepeatedChar` of scslre: what an element does to a character repeated over and over,
//! `/[consume]|(?=[assert])/`.
use super::super::super::analysis::cache::Analysis;
use super::super::super::analysis::chars::CharSet;
use super::super::super::analysis::chars::unicode_set::UnicodeSet;
use super::super::super::analysis::{is_empty_backreference, is_strict_backreference};
use super::super::super::ast::{Id, Kind, Look};

#[derive(Clone, PartialEq, Debug)]
pub struct Repeated {
    pub consume: CharSet,
    pub assert: CharSet,
}

impl Repeated {
    pub fn is_empty(&self) -> bool {
        self.assert.is_empty() && self.consume.is_empty()
    }

    fn of(consume: CharSet, assert: CharSet) -> Repeated {
        Repeated { consume, assert }
    }
}

/// `concatConsumedRepeatedChars`, asking for the next item only while the result is not empty.
pub fn concat(analysis: &Analysis, mut items: impl FnMut() -> Option<Repeated>) -> Repeated {
    let mut consume = analysis.env.empty.clone();
    let mut assert = analysis.env.all.clone();
    while let Some(char) = items() {
        consume = consume
            .intersect(&char.consume.union(&char.assert))
            .union(&char.consume.intersect(&assert));
        assert = assert.intersect(&char.assert);
        if assert.is_empty() && consume.is_empty() {
            break;
        }
    }
    Repeated::of(consume, assert)
}

/// `concatConsumedRepeatedChars` of a state and one more item.
pub fn concat_pair(analysis: &Analysis, state: Repeated, item: Repeated) -> Repeated {
    let mut items = [state, item].into_iter();
    concat(analysis, || items.next())
}

/// `unionConsumedRepeatedChars`.
pub fn union(empty: &CharSet, mut items: Vec<Repeated>) -> Repeated {
    if items.len() == 1 {
        return items.remove(0);
    }
    let mut consume = empty.clone();
    let mut assert = empty.clone();
    for other in &items {
        consume = consume.union(&other.consume);
        assert = assert.union(&other.assert);
    }
    Repeated::of(consume, assert)
}

/// `assertConsumedRepeatedChar`.
pub fn asserted(char: &Repeated) -> Repeated {
    Repeated::of(CharSet::empty(char.consume.max), char.consume.union(&char.assert))
}

/// `unicodeSetToConsumedRepeatedChar`.
fn of_set(set: &UnicodeSet) -> Repeated {
    let max = set.chars.max;
    let (empty, all) = (CharSet::empty(max), CharSet::all(max));
    let single = Repeated::of(set.chars.clone(), empty.clone());
    if set.is_empty() || set.words.is_empty() {
        return single;
    }
    let mut items = vec![single];
    for word in set.word_sets() {
        let Some((first, rest)) = word.split_first() else {
            items.push(Repeated::of(empty.clone(), all.clone()));
            continue;
        };
        let consume = rest.iter().fold(first.clone(), |consume, char| consume.intersect(char));
        items.push(Repeated::of(consume, empty.clone()));
    }
    union(&empty, items)
}

/// `getConsumedRepeatedChar` of an element or a list of alternatives.
pub fn repeated(analysis: &Analysis, id: Id) -> Repeated {
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    let env = analysis.env;
    let (empty, all) = (|| env.empty.clone(), || env.all.clone());
    match node.kind {
        Kind::Alternative => {
            let mut elements = node.children.iter();
            concat(analysis, || elements.next().map(|element| repeated(analysis, *element)))
        }
        Kind::Assertion(Look::Start | Look::End) if analysis.flags.multiline => {
            Repeated::of(empty(), env.line_terminator.clone())
        }
        Kind::Assertion(Look::Start | Look::End) => Repeated::of(empty(), empty()),
        Kind::Assertion(Look::Word) => word_boundary(analysis, id, node.negate),
        Kind::Assertion(_) => {
            let assert = asserted(&alternatives(analysis, &node.children));
            if node.negate {
                Repeated::of(empty(), assert.assert.negate())
            } else {
                assert
            }
        }
        Kind::CapturingGroup | Kind::Group | Kind::Pattern => alternatives(analysis, &node.children),
        Kind::Quantifier if node.max == 0.0 => Repeated::of(empty(), all()),
        Kind::Quantifier if node.min == 0.0 => Repeated::of(repeated(analysis, node.children[0]).consume, all()),
        Kind::Quantifier => repeated(analysis, node.children[0]),
        Kind::Backreference => {
            if is_empty_backreference(pattern, id, analysis.flags) {
                return Repeated::of(empty(), all());
            }
            let char = repeated(analysis, node.resolved[0]);
            if is_strict_backreference(pattern, id) {
                char
            } else {
                Repeated::of(char.consume, all())
            }
        }
        _ => of_set(&analysis.set(id)),
    }
}

fn alternatives(analysis: &Analysis, ids: &[Id]) -> Repeated {
    let items = ids.iter().map(|alternative| repeated(analysis, *alternative)).collect();
    union(&analysis.env.empty, items)
}

/// `\b == (?:(?<=\w)(?!\w)|(?<!\w)(?=\w))`, `\B` its negation: what the boundary lets a repeated character be, read
/// from the character after it, then the one before it.
fn word_boundary(analysis: &Analysis, id: Id, negate: bool) -> Repeated {
    let env = analysis.env;
    let (word, non_word) = (&env.word, &env.non_word);
    for backward in [false, true] {
        let after = analysis.first_char_after_alone(id, backward);
        if after.edge {
            continue;
        }
        if after.char.is_subset_of(word) {
            return Repeated::of(env.empty.clone(), if negate { word.clone() } else { non_word.clone() });
        }
        if after.char.is_subset_of(non_word) {
            return Repeated::of(env.empty.clone(), if negate { non_word.clone() } else { word.clone() });
        }
    }
    Repeated::of(
        env.empty.clone(),
        if negate { env.all.clone() } else { env.empty.clone() },
    )
}
