//! no-super-linear-backtracking: the `analyse` of scslre 0.3.0 (MIT) as the plugin calls it with its preset options,
//! `report: "certain"`, so no rejecting suffix is assumed, and no `Move` reports. Fixes stay with the plugin; a file
//! whose fix would throw there is handed back.
mod fix;
mod literal;
mod reach;
mod repeated;

use super::super::analysis::cache::Analysis;
use super::super::analysis::chars::CharSet;
use super::super::analysis::closest_ancestor;
use super::super::analysis::first::follow::{Ops, follow_after, follow_entering};
use super::super::analysis::matches_backward;
use super::super::ast::{Id, Kind, Pattern};
use super::super::run::Run;
use super::super::usage::{Usage, usage_of_pattern};
use reach::{can_reach_child, is_stared};
use repeated::{Repeated, asserted, concat_pair, repeated, union};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const RULE: &str = "regexp/no-super-linear-backtracking";

enum Kinds {
    Trade { start: Id, end: Id },
    Itself { quant: Id, parent: Id },
}

struct Report {
    kind: Kinds,
    char: CharSet,
    exponential: bool,
}

struct Scan<'a, 'p> {
    analysis: &'a Analysis<'p>,
    known: RefCell<HashMap<Id, Repeated>>,
    itself: RefCell<HashSet<(Id, Id)>>,
    trades: RefCell<HashSet<(Id, Id)>>,
    reports: RefCell<Vec<Report>>,
    /// Whether the plugin asks for fixes: `getReplaceRange` finds the whole pattern in the file.
    fixable: bool,
}

/// How a walk treats the quantifiers it enters: not at all (`getCRCAfterElement`), every one after the start, or every
/// one inside the start but the start itself.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Plain,
    After(Id),
    Inside(Id),
}

struct Walk<'s, 'a, 'p> {
    scan: &'s Scan<'a, 'p>,
    mode: Mode,
}

impl Ops<Repeated> for Walk<'_, '_, '_> {
    fn join(&mut self, states: Vec<Repeated>) -> Repeated {
        union(&self.scan.analysis.env.empty, states)
    }

    fn enter(&mut self, id: Id, state: Repeated, _backward: bool) -> Repeated {
        let quantifier = self.scan.pattern().node(id).kind == Kind::Quantifier;
        match self.mode {
            Mode::After(start) if quantifier => self.scan.check(start, id, &state),
            Mode::Inside(start) if quantifier && id != start => self.scan.check(start, id, &state),
            _ => {}
        }
        state
    }

    fn leave(&mut self, id: Id, state: Repeated) -> Repeated {
        match self.scan.pattern().node(id).kind {
            Kind::CapturingGroup | Kind::Group | Kind::Quantifier => state,
            _ => concat_pair(self.scan.analysis, state, self.scan.repeated(id)),
        }
    }

    fn continue_into(&mut self, _id: Id, state: &Repeated) -> bool {
        !state.is_empty()
    }

    fn continue_after(&mut self, id: Id, state: &Repeated) -> bool {
        !state.is_empty() && self.mode != Mode::Inside(id)
    }
}

impl<'a, 'p> Scan<'a, 'p> {
    fn pattern(&self) -> &'p Pattern {
        self.analysis.pattern
    }

    /// `getCRC`, kept per element.
    fn repeated(&self, id: Id) -> Repeated {
        if let Some(known) = self.known.borrow().get(&id) {
            return known.clone();
        }
        let found = repeated(self.analysis, id);
        self.known.borrow_mut().insert(id, found.clone());
        found
    }

    fn walk(&self, mode: Mode) -> Walk<'_, 'a, 'p> {
        Walk { scan: self, mode }
    }

    /// `getCRCAfterElement`.
    fn after(&self, id: Id) -> Repeated {
        let env = self.analysis.env;
        let initial = Repeated {
            consume: env.empty.clone(),
            assert: env.all.clone(),
        };
        follow_after(
            self.pattern(),
            id,
            initial,
            &mut self.walk(Mode::Plain),
            matches_backward(self.pattern(), id),
        )
    }

    /// `getVulnerableChar` with no rejecting suffix assumed.
    fn vulnerable(&self, prefix: &Repeated, quant: Id) -> CharSet {
        let vulnerable = self
            .repeated(quant)
            .consume
            .intersect(&prefix.consume.union(&prefix.assert));
        if vulnerable.is_empty() {
            return vulnerable;
        }
        vulnerable.without(&asserted(&self.after(quant)).assert)
    }

    fn is_ancestor(&self, ancestor: Id, id: Id) -> bool {
        self.pattern().ancestors(id).any(|at| at == ancestor)
    }

    /// `assertionBetweenParentAndChild`: the lookaround nearest the parent among those between the two.
    fn assertion_between(&self, parent: Id, child: Id) -> Option<Id> {
        let pattern = self.pattern();
        let between = pattern.ancestors(child).take_while(|at| *at != parent);
        between
            .filter(|at| matches!(pattern.node(*at).kind, Kind::Assertion(_)))
            .last()
    }

    /// The quantifier and its parent quantifier when one of the pair holds the other, or one quantifier reaches itself.
    fn nested(&self, start: Id, end: Id) -> Option<(Id, Id)> {
        let pattern = self.pattern();
        if start == end {
            let parent = pattern
                .ancestors(start)
                .find(|at| pattern.node(*at).kind == Kind::Quantifier);
            if parent.is_none() {
                self.analysis.refused.set(true);
            }
            return parent.map(|parent| (start, parent));
        }
        if self.is_ancestor(end, start) {
            return Some((start, end));
        }
        self.is_ancestor(start, end).then_some((end, start))
    }

    /// `checkQuantifier`.
    fn check(&self, start: Id, end: Id, state: &Repeated) {
        if self.pattern().node(end).max != f64::INFINITY {
            return;
        }
        let char = self.vulnerable(state, end);
        if char.is_empty() {
            return;
        }
        let nested = self.nested(start, end);
        if let Some(assertion) = nested.and_then(|(quant, parent)| self.assertion_between(parent, quant)) {
            if self.trades.borrow_mut().insert((start, assertion)) {
                self.fix_throws(start, end);
                self.add(Kinds::Trade { start, end }, char, false);
            }
            return;
        }
        if let Some((quant, parent)) = nested {
            let reaches = |backward| can_reach_child(self.analysis, parent, quant, &char, backward);
            if reaches(false) && reaches(true) {
                if self.itself.borrow_mut().insert((quant, parent)) {
                    self.add(Kinds::Itself { quant, parent }, char, is_stared(self.pattern(), parent));
                }
                return;
            }
        }
        if self.trades.borrow_mut().insert((start, end)) {
            self.fix_throws(start, end);
            let exponential = is_stared(self.pattern(), closest_ancestor(self.pattern(), start, end));
            self.add(Kinds::Trade { start, end }, char, exponential);
        }
    }

    /// Hands the file back where the plugin's fix of the report would throw.
    fn fix_throws(&self, start: Id, end: Id) {
        let trade = fix::Trade {
            analysis: self.analysis,
            start,
            end,
        };
        if self.fixable && trade.throws() {
            self.analysis.refused.set(true);
        }
    }

    fn add(&self, kind: Kinds, char: CharSet, exponential: bool) {
        self.reports.borrow_mut().push(Report {
            kind,
            char,
            exponential,
        });
    }

    /// `onQuantifierLeave` of an unbounded quantifier: the quantifiers its characters can be traded with, after it
    /// and inside it.
    fn quantifier(&self, node: Id) {
        let pattern = self.pattern();
        let start = self.repeated(pattern.element(node));
        if start.consume.is_empty() {
            return;
        }
        let backward = matches_backward(pattern, node);
        follow_after(
            pattern,
            node,
            start.clone(),
            &mut self.walk(Mode::After(node)),
            backward,
        );
        follow_entering(pattern, node, start, &mut self.walk(Mode::Inside(node)), backward);
    }
}

/// The quantifiers in the order the visitor leaves them.
fn left_quantifiers(pattern: &Pattern, id: Id, found: &mut Vec<Id>) {
    for child in pattern.children(id) {
        left_quantifiers(pattern, *child, found);
    }
    if pattern.node(id).kind == Kind::Quantifier {
        found.push(id);
    }
}

fn analyse(analysis: &Analysis, fixable: bool) -> Vec<Report> {
    let scan = Scan {
        analysis,
        known: RefCell::default(),
        itself: RefCell::default(),
        trades: RefCell::default(),
        reports: RefCell::default(),
        fixable,
    };
    let mut quantifiers = Vec::new();
    left_quantifiers(analysis.pattern, 0, &mut quantifiers);
    for node in quantifiers {
        if analysis.pattern.node(node).max == f64::INFINITY {
            scan.quantifier(node);
        }
    }
    scan.reports.into_inner()
}

/// Whether the analysis finds a quantifier that can trade characters with itself or another: the rule's verdict
/// without its reports, which Java's REDOS asks so both regex rules judge a repetition alike.
pub fn backtracks(analysis: &Analysis) -> bool {
    !analyse(analysis, false).is_empty()
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    let units = run.pattern.units.len() as u32;
    let fixable = run.source.replaceable(run.context.file.text, 0, units);
    let reports = analyse(&run.analysis, fixable);
    let mut partial = None;
    for report in reports {
        let exp = if report.exponential {
            " This is going to cause exponential backtracking resulting in exponential worst-case runtime behavior."
        } else if *partial.get_or_insert_with(|| used_in_part(run)) {
            " This might cause exponential backtracking."
        } else {
            ""
        };
        let ignore_case = if run.flags.ignore_case { "i" } else { "" };
        let attack = format!("/{}+/{ignore_case}", literal::char_literal(&report.char));
        let polynomial = format!(
            "Using any string accepted by {attack}, this can be exploited to cause at least polynomial backtracking.{exp}"
        );
        match report.kind {
            Kinds::Itself { quant, parent } => {
                let parent = run.mention(parent);
                let message = format!("This quantifier can reach itself via the loop {parent}. {polynomial}");
                run.report_node(RULE, quant, message);
            }
            Kinds::Trade { start, end } => {
                let (start_text, end_text) = (run.mention(start), run.mention(end));
                let message =
                    format!("The quantifier {start_text} can exchange characters with {end_text}. {polynomial}");
                run.report_union(RULE, start, end, message);
            }
        }
    }
}

/// `getUsageOfPattern() !== UsageOfPattern.whole`.
fn used_in_part(run: &Run) -> bool {
    let Some((_, scopes)) = run.context.estree else {
        return false;
    };
    usage_of_pattern(scopes, run.regexp) != Usage::Whole
}
