//! Rules on what quantifiers repeat: no-misleading-capturing-group, optimal-lookaround-quantifier,
//! optimal-quantifier-concatenation.
mod concatenation;
mod lookaround;
mod misleading;
mod pairs;
mod simplify;

use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::run::{Run, mention};

pub fn check(run: &mut Run) {
    concatenation::check(run);
    lookaround::check(run);
    misleading::check(run);
}

/// `getSingleRepeatedChar`: the largest set whose every repetition the element matches.
pub fn single_repeated(analysis: &Analysis, id: Id) -> CharSet {
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    let intersection = |sets: &mut dyn Iterator<Item = CharSet>| {
        let mut total: Option<CharSet> = None;
        for set in sets {
            let next = match total {
                None => set,
                Some(total) => total.intersect(&set),
            };
            if next.is_empty() {
                return next;
            }
            total = Some(next);
        }
        total.unwrap_or_else(|| analysis.empty())
    };
    match node.kind {
        Kind::Alternative => intersection(&mut node.children.iter().map(|child| single_repeated(analysis, *child))),
        Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass => {
            let set = analysis.set(id);
            if set.words.is_empty() {
                return set.chars.clone();
            }
            let mut words = set.word_sets();
            if !set.chars.is_empty() {
                words.push(vec![set.chars.clone()]);
            }
            words
                .into_iter()
                .map(|word| intersection(&mut word.into_iter()))
                .fold(analysis.empty(), |union, set| union.union(&set))
        }
        Kind::CapturingGroup | Kind::Group => node
            .children
            .iter()
            .map(|alternative| single_repeated(analysis, *alternative))
            .fold(analysis.empty(), |union, set| union.union(&set)),
        Kind::Quantifier if node.max != 0.0 => single_repeated(analysis, node.children[0]),
        _ => analysis.empty(),
    }
}

/// `joinEnglishList` of the quantifiers, each mentioned.
fn cause(run: &mut Run, dependencies: &[Id]) -> String {
    let mentioned: Vec<String> = dependencies.iter().map(|at| run.mention(*at)).collect();
    match mentioned.as_slice() {
        [] => "none".to_string(),
        [only] => only.clone(),
        [one, other] => format!("{one} and {other}"),
        [init @ .., last] => format!("{}, and {last}", init.join(", ")),
    }
}

/// A string quoted as `mention` quotes it.
fn quoted(text: &str) -> String {
    mention(text)
}

fn has_capturing_group(run: &Run, id: Id) -> bool {
    run.pattern.has_descendant(id, Kind::CapturingGroup)
}
