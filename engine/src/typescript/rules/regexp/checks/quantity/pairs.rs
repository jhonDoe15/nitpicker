//! The pairs of adjacent elements optimal-quantifier-concatenation reads: `getQuantifiersReplacement` and
//! `getNestedReplacement`, which say two elements in one quantifier.
use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::checks::quantifiers::{Quant, quant_text};
/// `getSingleConsumedChar`: the set when the element always consumes one character of it, and whether it does.
fn single(analysis: &Analysis, id: Id) -> (CharSet, bool) {
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    match node.kind {
        Kind::Alternative => match node.children.as_slice() {
            [only] => single(analysis, *only),
            _ => (analysis.empty(), false),
        },
        Kind::Character | Kind::CharacterSet(_) | Kind::CharacterClass | Kind::ExpressionCharacterClass => {
            let set = analysis.set(id);
            (set.chars.clone(), set.words.is_empty())
        }
        Kind::Group | Kind::CapturingGroup => {
            let results: Vec<(CharSet, bool)> = node
                .children
                .iter()
                .map(|alternative| single(analysis, *alternative))
                .collect();
            let char = results
                .iter()
                .fold(analysis.empty(), |union, (set, _)| union.union(set));
            (char, results.iter().all(|(_, complete)| *complete))
        }
        _ => (analysis.empty(), false),
    }
}

fn is_group_or_character(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Group
            | Kind::CapturingGroup
            | Kind::Character
            | Kind::CharacterClass
            | Kind::CharacterSet(_)
            | Kind::ExpressionCharacterClass
    )
}

/// `quantize`: the element with the count, `None` where its text holds a lone surrogate.
fn quantize(analysis: &Analysis, element: Id, quant: Quant) -> Option<String> {
    if quant.min == 0.0 && quant.max == 0.0 {
        return Some(String::new());
    }
    let raw = analysis.pattern.raw(element)?;
    if quant.min == 1.0 && quant.max == 1.0 {
        return Some(raw);
    }
    Some(raw + &quant_text(quant))
}

pub enum Found {
    Both {
        message: &'static str,
        raw: String,
    },
    Nested {
        message: &'static str,
        raw: String,
        nested: Id,
        dominate: Id,
    },
}

impl Found {
    pub fn raw(&self) -> &str {
        match self {
            Found::Both { raw, .. } | Found::Nested { raw, .. } => raw,
        }
    }
}

pub struct Pairs<'a, 'p> {
    pub analysis: &'a Analysis<'p>,
}

fn quant_of(analysis: &Analysis, id: Id) -> Quant {
    let node = analysis.pattern.node(id);
    Quant {
        min: node.min,
        max: node.max,
        greedy: Some(node.greedy),
    }
}

impl Pairs<'_, '_> {
    fn node(&self, id: Id) -> &crate::typescript::rules::regexp::ast::Node {
        self.analysis.pattern.node(id)
    }

    fn element(&self, id: Id) -> Id {
        self.node(id).children[0]
    }

    /// `getQuantifiersReplacement`.
    fn quantifiers(&self, left: Id, right: Id) -> Option<Option<Found>> {
        let (l, r) = (quant_of(self.analysis, left), quant_of(self.analysis, right));
        if l.min == l.max || r.min == r.max || l.greedy != r.greedy {
            return Some(None);
        }
        let (l_single, l_complete) = single(self.analysis, self.element(left));
        let (r_single, r_complete) = single(self.analysis, self.element(right));
        let possible = |set: &CharSet, complete: bool, id: Id| {
            if complete {
                set.clone()
            } else {
                self.analysis.consumed_chars(self.element(id)).0
            }
        };
        let l_possible = possible(&l_single, l_complete, left);
        let r_possible = possible(&r_single, r_complete, right);
        let greedy = l.greedy;
        let (l_quant, r_quant) = if l_complete && r_complete && l_single == r_single {
            (
                Quant {
                    min: l.min + r.min,
                    max: l.max + r.max,
                    greedy,
                },
                Quant {
                    min: 0.0,
                    max: 0.0,
                    greedy,
                },
            )
        } else if r.max.is_infinite() && r_single.is_superset_of(&l_possible) {
            (
                Quant {
                    min: l.min,
                    max: l.min,
                    greedy,
                },
                r,
            )
        } else if l.max.is_infinite() && l_single.is_superset_of(&r_possible) {
            (
                l,
                Quant {
                    min: r.min,
                    max: r.min,
                    greedy,
                },
            )
        } else {
            return Some(None);
        };
        let raw = quantize(self.analysis, self.element(left), l_quant)?
            + &quantize(self.analysis, self.element(right), r_quant)?;
        let message = if l_quant.max == 0.0 && r.max == r_quant.max && r.min == r_quant.min {
            "removeLeft"
        } else if r_quant.max == 0.0 && l.max == l_quant.max && l.min == l_quant.min {
            "removeRight"
        } else {
            "replace"
        };
        Some(Some(Found::Both { message, raw }))
    }

    /// `asRepeatedElement`: the element and how often it repeats, for a group, a character or a constant quantifier.
    fn repeated(&self, id: Id) -> Option<(Id, f64)> {
        let node = self.node(id);
        if node.kind == Kind::Quantifier {
            let element = self.element(id);
            return (node.min == node.max && node.min > 0.0 && is_group_or_character(self.node(element).kind))
                .then_some((element, node.min));
        }
        is_group_or_character(node.kind).then_some((id, 1.0))
    }

    /// `getQuantifierRepeatedElementReplacement` of a quantifier and a repeated element on either side.
    fn with_repeated(
        &self,
        quantifier: Id,
        (element, count): (Id, f64),
        quantifier_first: bool,
    ) -> Option<Option<Found>> {
        let (left_element, right_element) = if quantifier_first {
            (self.element(quantifier), element)
        } else {
            (element, self.element(quantifier))
        };
        let (l_single, l_complete) = single(self.analysis, left_element);
        if !l_complete {
            return Some(None);
        }
        let (r_single, r_complete) = single(self.analysis, right_element);
        if !r_complete || r_single != l_single {
            return Some(None);
        }
        let quant = quant_of(self.analysis, quantifier);
        let sum = Quant {
            min: quant.min + count,
            max: quant.max + count,
            greedy: quant.greedy,
        };
        let raw = self.analysis.pattern.raw(self.element(quantifier))? + &quant_text(sum);
        Some(Some(Found::Both {
            message: "combine",
            raw,
        }))
    }

    /// `nestedQuantifiers`: the quantifiers at the start or end of the element.
    fn nested(&self, id: Id, at_start: bool, found: &mut Vec<Id>) {
        let node = self.node(id);
        match node.kind {
            Kind::Alternative => {
                let edge = if at_start {
                    node.children.first()
                } else {
                    node.children.last()
                };
                if let Some(edge) = edge {
                    self.nested(*edge, at_start, found);
                }
            }
            Kind::CapturingGroup | Kind::Group => node
                .children
                .iter()
                .for_each(|alternative| self.nested(*alternative, at_start, found)),
            Kind::Quantifier => {
                found.push(id);
                if node.max == 1.0 {
                    self.nested(node.children[0], at_start, found);
                }
            }
            _ => {}
        }
    }

    /// `getNestedReplacement`.
    fn nested_replacement(&self, dominate: Id, nested: Id) -> Option<Option<Found>> {
        let (d, n) = (quant_of(self.analysis, dominate), quant_of(self.analysis, nested));
        if d.greedy != n.greedy || d.max.is_finite() || n.min == n.max {
            return Some(None);
        }
        let (char, _) = single(self.analysis, self.element(dominate));
        if char.is_empty() || !char.is_superset_of(&self.analysis.consumed_chars(self.element(nested)).0) {
            return Some(None);
        }
        let (message, raw) = if n.min == 0.0 {
            ("nestedRemove", String::new())
        } else {
            (
                "nestedReplace",
                quantize(self.analysis, self.element(nested), Quant { max: n.min, ..n })?,
            )
        };
        Some(Some(Found::Nested {
            message,
            raw,
            nested,
            dominate,
        }))
    }

    /// `ignoreReplacement`: a `?` beside a group or character is not worth reporting when the result is no shorter.
    fn ignored(&self, left: Id, right: Id, found: &Found) -> bool {
        let length = |id: Id| u64::from(self.node(id).end - self.node(id).start);
        let longer = length(left) + length(right) <= found.raw().encode_utf16().count() as u64;
        let optional =
            |id: Id| self.node(id).kind == Kind::Quantifier && self.node(id).min == 0.0 && self.node(id).max == 1.0;
        longer
            && ((optional(left) && is_group_or_character(self.node(right).kind))
                || (optional(right) && is_group_or_character(self.node(left).kind)))
    }

    /// `getReplacement`; the outer `None` where a text holds a lone surrogate.
    pub fn replacement(&self, left: Id, right: Id) -> Option<Option<Found>> {
        let is_quantifier = |id: Id| self.node(id).kind == Kind::Quantifier;
        let keep = |found: Option<Found>| found.filter(|found| !self.ignored(left, right, found));
        if is_quantifier(left) && is_quantifier(right) {
            if let Some(found) = keep(self.quantifiers(left, right)?) {
                return Some(Some(found));
            }
        }
        if is_quantifier(left) {
            if let Some(repeated) = self.repeated(right) {
                if let Some(found) = keep(self.with_repeated(left, repeated, true)?) {
                    return Some(Some(found));
                }
            }
        }
        if is_quantifier(right) {
            if let Some(repeated) = self.repeated(left) {
                if let Some(found) = keep(self.with_repeated(right, repeated, false)?) {
                    return Some(Some(found));
                }
            }
        }
        for (dominate, other, at_start) in [(left, right, true), (right, left, false)] {
            if !is_quantifier(dominate) || self.node(dominate).max.is_finite() {
                continue;
            }
            let mut nested = Vec::new();
            self.nested(other, at_start, &mut nested);
            for each in nested {
                if let Some(found) = self.nested_replacement(dominate, each)? {
                    return Some(Some(found));
                }
            }
        }
        Some(None)
    }
}
