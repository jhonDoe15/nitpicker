//! Closed evidence that a regular expression runs in time linear in its input (#4047). The JavaScript backtracking
//! check only builds attacks from one character set and models one match attempt, so its silence alone proves
//! nothing. REDOS drops a pattern only when this module also finds it unambiguous and the site anchored.
//!
//! Unambiguous: the pattern's Glushkov position automaton is deterministic and every follow edge has one
//! derivation. Each character or class occurrence is a position; nullable, first, last and follow are computed the
//! usual way, a repetition adding last to first edges. From the start and from every position, no two positions
//! that can come next may share a character, so a backtracking matcher has one way to take each character; and no
//! edge may come from two constructs (`(a+)+` loops `a` to `a` twice), so it has one way to account for it.
//!
//! Undecided, so reported: a repeated group whose body can match empty; a counted repetition with a variable count
//! (`{n,m}`, `{n,}`) other than on a single character or class outside any repeated group, where it is read as `+`
//! or `*`; an exact count on a group; a lazy or possessive quantifier; a lookaround; anything not parsed.
//!
//! Anchored: `String.matches`, or a pattern whose text starts with `^` outside any alternation, so a `find()` tries
//! one start only.
use super::pattern::{Chars, Item, Node, parse};
use std::collections::BTreeSet;

/// The largest exact count read as copies of its character or class.
const COPIES: u32 = 64;

/// What a sub-expression contributes to the automaton.
struct Part {
    nullable: bool,
    first: Vec<usize>,
    last: Vec<usize>,
}

#[derive(Default)]
struct Automaton {
    positions: Vec<Chars>,
    follow: Vec<BTreeSet<usize>>,
    twice: bool,
}

impl Automaton {
    fn position(&mut self, set: Chars) -> Part {
        self.positions.push(set);
        self.follow.push(BTreeSet::new());
        let at = self.positions.len() - 1;
        Part { nullable: false, first: vec![at], last: vec![at] }
    }

    /// Adds the follow edges from every `from` to every `to`, noting an edge that already had a derivation.
    fn link(&mut self, from: &[usize], to: &[usize]) {
        for source in from {
            for target in to {
                self.twice |= !self.follow[*source].insert(*target);
            }
        }
    }

    fn alternation(&mut self, alternatives: &[Vec<Item>], looped: bool) -> Option<Part> {
        let mut part = Part { nullable: false, first: Vec::new(), last: Vec::new() };
        for alternative in alternatives {
            let found = self.sequence(alternative, looped)?;
            part.nullable |= found.nullable;
            part.first.extend(found.first);
            part.last.extend(found.last);
        }
        Some(part)
    }

    fn sequence(&mut self, items: &[Item], looped: bool) -> Option<Part> {
        let mut part = Part { nullable: true, first: Vec::new(), last: Vec::new() };
        for item in items {
            let found = self.item(item, looped)?;
            self.link(&part.last, &found.first);
            if part.nullable {
                part.first.extend(found.first.iter().copied());
            }
            part.last = if found.nullable { [part.last, found.last].concat() } else { found.last };
            part.nullable &= found.nullable;
        }
        Some(part)
    }

    /// One item with its quantifier; `looped` says a repeated group encloses it.
    fn item(&mut self, item: &Item, looped: bool) -> Option<Part> {
        let set = match item.node {
            Node::Set(set) => Some(set),
            _ => None,
        };
        let plain_loop = item.max.is_none() && item.min <= 1;
        match (item.min, item.max) {
            (1, Some(1)) => self.node(&item.node, looped),
            (0, Some(1)) => self.node(&item.node, looped).map(|part| Part { nullable: true, ..part }),
            (count, Some(max)) if count == max && (2..=COPIES).contains(&count) => {
                let set = set?;
                let mut part = self.position(set);
                for _ in 1..count {
                    let next = self.position(set);
                    self.link(&part.last, &next.first);
                    part.last = next.last;
                }
                Some(part)
            }
            (min, _) if plain_loop || set.is_some() && !looped && item.max != Some(item.min) => {
                let part = self.node(&item.node, true)?;
                if part.nullable {
                    return None;
                }
                self.link(&part.last, &part.first);
                Some(Part { nullable: min == 0, ..part })
            }
            _ => None,
        }
    }

    fn node(&mut self, node: &Node, looped: bool) -> Option<Part> {
        match node {
            Node::Set(set) => Some(self.position(*set)),
            Node::Anchor(_) => Some(Part { nullable: true, first: Vec::new(), last: Vec::new() }),
            Node::Group(alternatives) => self.alternation(alternatives, looped),
            Node::Look => None,
        }
    }

    /// Whether no two of the positions share a character.
    fn apart(&self, positions: impl IntoIterator<Item = usize>) -> bool {
        let sets: Vec<Chars> = positions.into_iter().map(|at| self.positions[at]).collect();
        sets.iter().enumerate().all(|(at, set)| sets[at + 1..].iter().all(|other| set.disjoint(*other)))
    }
}

/// Whether the pattern is unambiguous as the module doc says; `None` when it cannot tell.
pub fn unambiguous(text: &str) -> Option<bool> {
    let mut automaton = Automaton::default();
    let start = automaton.alternation(&parse(text)?, false)?;
    let deterministic = automaton.apart(start.first.iter().copied()) && automaton.follow.iter().all(|next| automaton.apart(next.iter().copied()));
    Some(deterministic && !automaton.twice)
}

/// Whether the pattern text starts with `^` outside any alternation, so a `find()` tries one start only.
pub fn anchored(text: &str) -> bool {
    parse(text).is_some_and(|top| {
        top.len() == 1 && top[0].first().is_some_and(|first| matches!(first.node, Node::Anchor(true)) && first.min == 1)
    })
}

#[cfg(test)]
mod tests {
    use super::{anchored, unambiguous};

    #[test]
    fn only_a_deterministic_automaton_with_single_derivations_is_unambiguous() {
        let accepted = [
            "^[A-F]+(?::[A-F]+)*$",
            "^(#[0-9]+;)*[0-9]+$",
            r"^[a-z]{2,6}(?:\.[0-9]+)?$",
            r"^(?:ab|cd)+;$",
            "^x{3}-[0-9]+$",
            r"^[\d]+\t(?<tag>;[a-z]+)+\x2E\u0041.$",
        ];
        for text in accepted {
            assert_eq!(unambiguous(text), Some(true), "{text}");
        }
        let rejected = [
            "^((ab)+)*(ab)+$",
            "^((?:[a-z][0-9])+)*(?:[a-z][0-9])+$",
            r"^(([a-z]+\.)+)+$",
            "^(?:(?:-[a-z]+)+)+$",
            r"^([a-z.]+\.)+[a-z]+$",
            "^(q[0-9a-z]*)+$",
            "^(a|ab)+$",
            "^(ab)+(ab)+$",
            "^[a-z]+(?:x[a-z]+)*$",
            "^(?:(?:;[a]?[a]?c*)+x)+$",
            "^(?:(?:ab)+)?(?:ab)+$",
            "^(?:(?:ab)+)(?:ab)+(?:#[0-9]+;)*$",
            "^((?:[a-f][0-9])+)(?:[a-f][0-9])+(#[0-9]+;)*$",
            "^(#((?:ab)+)(?:ab)+;)*$",
            "^a*a*(b+)*c$",
            "(a+)+",
        ];
        for text in rejected {
            assert_eq!(unambiguous(text), Some(false), "{text}");
        }
        let undecided = [
            "^((ab)*)+$",
            r"^(?:(?:[a-z0-9]{1,63}[-]?)+\.)+[a-z]+$",
            "^(?:(?:(?:ab)?(?:ab)?)+;)+$",
            "^(?:(?:ab)?(?:ab)?)+?$",
            "^([a-z]{1,8}(?:-[0-9]+)?/)+[A-Z]+$",
            "(ab){2}",
            "x{80}",
            "(?=a)(b+;)+",
            "(a",
            r"\q",
        ];
        for text in undecided {
            assert_eq!(unambiguous(text), None, "{text}");
        }
    }

    #[test]
    fn a_leading_caret_outside_alternation_anchors() {
        assert!(anchored("^(#[0-9]+;)*$"));
        assert!(!anchored("(#[0-9]+;)*[0-9]+"));
        assert!(!anchored("^a|b"));
        assert!(!anchored("x^"));
        assert!(!anchored("(a"));
    }
}
