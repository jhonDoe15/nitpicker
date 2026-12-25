//! Whether scslre's `fixTrade` throws for a report. ESLint and oxlint's plugin host both ask a rule's fix as soon as
//! it reports, so a fix that throws makes the plugin fail the whole file. Only the steps that can throw are followed:
//! refa's case check of a printed class with the `i` flag, and the automaton `characterInBetween` builds, which runs
//! out of nodes for large minimums. Past the minimums where refa was checked to stay in bounds, the file is handed
//! back rather than guessed.
use super::super::super::analysis::Flags;
use super::super::super::analysis::cache::Analysis;
use super::super::super::analysis::chars::CharSet;
use super::super::super::analysis::{is_potentially_zero_length, matches_backward};
use super::super::super::ast::{Id, Kind};
use super::literal::{Choice, ignore_case_choice};

/// The largest quantifier minimum `characterInBetween` was checked for: every layout of three character sets, either
/// direction, builds its automaton and regex within refa's 10,000-node limits up to here.
const CHECKED_MIN: f64 = 4.0;

pub struct Trade<'a, 'p> {
    pub analysis: &'a Analysis<'p>,
    pub start: Id,
    pub end: Id,
}

fn is_character(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass
    )
}

/// `charToLiteral(set, flags)` throws where the `i` flag is asked for and the class is not closed under case.
fn literal_throws(set: &CharSet, flags: Flags) -> bool {
    flags.ignore_case && ignore_case_choice(set, flags.unicode || flags.unicode_sets) == Choice::Forbidden
}

impl Trade<'_, '_> {
    fn node(&self, id: Id) -> &super::super::super::ast::Node {
        self.analysis.pattern.node(id)
    }

    fn element(&self, quantifier: Id) -> Id {
        self.analysis.pattern.element(quantifier)
    }

    fn raw(&self, id: Id) -> &[u16] {
        let node = self.node(id);
        &self.analysis.pattern.units[node.start as usize..node.end as usize]
    }

    fn character_quantifier(&self, id: Id) -> bool {
        self.node(id).kind == Kind::Quantifier && is_character(self.node(self.element(id)).kind)
    }

    /// `equalElements`.
    fn equal_elements(&self, one: Id, other: Id) -> bool {
        let (one_element, other_element) = (self.element(one), self.element(other));
        if self.raw(one_element) == self.raw(other_element) {
            return true;
        }
        self.character_quantifier(one)
            && self.character_quantifier(other)
            && *self.analysis.set(one_element) == *self.analysis.set(other_element)
    }

    /// Whether `fixTrade` throws.
    pub fn throws(&self) -> bool {
        let pattern = self.analysis.pattern;
        let (start, end) = (self.start, self.end);
        if pattern.has_descendant(start, Kind::CapturingGroup) || pattern.has_descendant(end, Kind::CapturingGroup) {
            return false;
        }
        let parent = pattern.parent(start);
        if parent != pattern.parent(end) {
            return false;
        }
        let backward = matches_backward(pattern, start);
        if backward != (self.node(start).start >= self.node(end).start) {
            return false;
        }
        let Some(parent) = parent else { return false };
        let elements = pattern.children(parent);
        let index = |id: Id| elements.iter().position(|element| *element == id).unwrap_or(0);
        let (low, high) = (index(start).min(index(end)), index(start).max(index(end)));
        match elements.get(low + 1..high).unwrap_or_default() {
            [] => self.neighbors(),
            [single] if self.node(*single).kind == Kind::Quantifier => self.quantifier_between(*single, backward),
            [single] if is_character(self.node(*single).kind) => self.character_between(*single),
            _ => false,
        }
    }

    /// `neighboringQuantifiers`.
    fn neighbors(&self) -> bool {
        if self.equal_elements(self.start, self.end) {
            return false;
        }
        self.character_quantifier(self.start) && self.character_quantifier(self.end) && self.single_chars()
    }

    /// `neighboringSingleCharQuantifiers`: the classes it prints.
    fn single_chars(&self) -> bool {
        let start = self.analysis.set(self.element(self.start));
        let end = self.analysis.set(self.element(self.end));
        if !start.words.is_empty() || !end.words.is_empty() {
            return false;
        }
        if start.chars.is_subset_of(&end.chars) || end.chars.is_subset_of(&start.chars) {
            return false;
        }
        let flags = self.analysis.flags;
        literal_throws(&end.chars.without(&start.chars), flags)
            || (self.node(self.end).min != 0.0 && literal_throws(&end.chars.intersect(&start.chars), flags))
    }

    /// `quantifierInBetween`.
    fn quantifier_between(&self, between: Id, backward: bool) -> bool {
        let (pattern, flags) = (self.analysis.pattern, self.analysis.flags);
        let node = self.node(between);
        let elements = [self.element(self.start), self.element(self.end), self.element(between)];
        let empty = elements
            .iter()
            .any(|at| is_potentially_zero_length(pattern, *at, flags));
        if node.max == 0.0 || node.min != 0.0 || empty {
            return false;
        }
        let [start, end, between] = elements.map(|at| self.analysis.first_consumed_alone(at, backward).char);
        if !start.is_disjoint_with(&between) || !end.is_disjoint_with(&between) {
            return false;
        }
        let optional = self.node(self.end).min == 0.0 || self.node(self.start).min == 0.0;
        if self.equal_elements(self.start, self.end) && optional {
            return false;
        }
        self.character_quantifier(self.start) && self.character_quantifier(self.end) && self.single_chars()
    }

    /// `characterInBetween`: the automaton of `start between end`, checked only up to `CHECKED_MIN`.
    fn character_between(&self, between: Id) -> bool {
        let (start, end) = (self.element(self.start), self.element(self.end));
        if self.raw(start) == self.raw(end) && self.raw(start) == self.raw(between) {
            return false;
        }
        let greedy = self.node(self.start).greedy && self.node(self.end).greedy;
        if !(self.character_quantifier(self.start) && self.character_quantifier(self.end) && greedy) {
            return false;
        }
        let sets = [start, end, between].map(|at| self.analysis.set(at));
        if sets.iter().any(|set| !set.words.is_empty()) {
            return false;
        }
        let flags = self.analysis.flags;
        let open = sets.iter().any(|set| literal_throws(&set.chars, flags));
        open || self.node(self.start).min.max(self.node(self.end).min) > CHECKED_MIN
    }
}
