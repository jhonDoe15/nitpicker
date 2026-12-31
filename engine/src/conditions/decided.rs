//! `decided-condition`: the conditions of a unit that what comes before them already decides.
use super::coercions::coercions_in;
use super::facts::effects::names_of;
use super::facts::solve::{Solver, has_models, relevant, terms};
use super::facts::terms::term_of;
use super::facts::{Fact, Facts, joined};
use super::flow::sites::{at_end, chain_operands};
use super::flow::{Check, Flow, Tested};
use super::node::{NodeMap, Tree, same};
use super::unit::{Shared, Unit};
use super::walk::{Reading, after_operand, by_line, flow_of, operand_key, sites_of, unit_checks};
use crate::solver::Verdict;
use crate::typescript::rules::logic_terms::Term;
use std::collections::HashSet;
use std::rc::Rc;

const MAX_CHECKS: usize = 200;

/// Which part of the code a verdict is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Condition,
    /// An operand of a longer condition.
    Operand,
    /// A value that is turned into a boolean it already is.
    Value,
}

pub struct Found {
    pub node: Tree,
    pub holds: bool,
    pub part: Part,
    pub reason: String,
}

struct Scan {
    flow: Flow,
    solver: Solver,
    checked: NodeMap<()>,
    coerced: NodeMap<()>,
    found: Vec<Found>,
}

impl Scan {
    fn term(&self, node: &Tree) -> Option<Term> {
        term_of(node, &self.flow.scope.terms())
    }

    /// The facts that prove the verdict: without the assertions where these are not needed, and none for a
    /// condition that only fails because of one.
    fn proving(&mut self, known: Vec<Rc<Fact>>, query: &Term, verdict: Verdict) -> Option<Vec<Rc<Fact>>> {
        let own: Vec<Rc<Fact>> = known.iter().filter(|fact| !fact.assertion).cloned().collect();
        if own.len() == known.len() {
            return Some(known);
        }
        if self.solver.solve(&terms(&own), query) == verdict {
            return Some(own);
        }
        (verdict == Verdict::True).then_some(known)
    }

    fn decision(&mut self, node: &Tree, query: &Term, facts: &Facts, part: Part) -> Option<(Verdict, Vec<Rc<Fact>>)> {
        let seen = match part {
            Part::Value => &mut self.coerced,
            _ => &mut self.checked,
        };
        let is_reported = self.found.iter().any(|found| same(&found.node, node));
        if seen.has(node) || is_reported || seen.len() >= MAX_CHECKS {
            return None;
        }
        let known = relevant(facts, names_of(node));
        if known.is_empty() && !has_models(query) {
            return None;
        }
        seen.insert(node, ());
        let verdict = self.solver.solve(&terms(&known), query);
        if !matches!(verdict, Verdict::True | Verdict::False) {
            return None;
        }
        Some((verdict, self.proving(known, query, verdict)?))
    }

    /// Whether the query is decided, which is then reported.
    fn check(&mut self, node: &Tree, query: Option<Term>, facts: &Facts, part: Part) -> bool {
        let Some(query) = query else { return false };
        let Some((verdict, basis)) = self.decision(node, &query, facts, part) else {
            return false;
        };
        let reason = self.solver.reason(&basis, &query, verdict);
        self.found.push(Found {
            node: node.clone(),
            holds: verdict == Verdict::True,
            part,
            reason,
        });
        true
    }

    fn check_condition(&mut self, node: &Tree, facts: &Facts, part: Part) -> bool {
        let query = if node.via_helper { None } else { self.term(node) };
        let known = at_end(node, facts, &self.flow);
        self.check(node, query, &known, part)
    }

    fn check_chain(&mut self, node: &Tree, facts: &Facts) {
        if self.check_condition(node, facts, Part::Condition) || !node.is_chain() {
            return;
        }
        let mut known = facts.clone();
        let mut repeated = HashSet::new();
        for operand in chain_operands(node) {
            if repeated.insert(operand_key(&operand, &self.flow)) {
                self.check_condition(&operand, &known, Part::Operand);
            }
            known = after_operand(&known, node, &operand, &self.flow);
        }
    }

    fn check_found(&mut self, check: &Check) {
        let facts = &check.facts;
        for (node, known) in sites_of(check, &self.flow) {
            self.check_chain(&node, &known);
        }
        let (Tested::Condition(root) | Tested::Expression(root)) = &check.tested;
        for site in coercions_in(root, &self.flow) {
            let known = joined(facts, site.facts.iter().cloned());
            self.check(&site.node, Some(site.query), &known, Part::Value);
        }
    }
}

pub fn decided_conditions(source: &Tree, unit: &Unit, shared: &Shared) -> Vec<Found> {
    let (tree, flow) = flow_of(source, unit, shared, Reading::Conditions);
    let checks = unit_checks(&tree, &flow);
    let mut scan = Scan {
        flow,
        solver: Solver::default(),
        checked: NodeMap::default(),
        coerced: NodeMap::default(),
        found: Vec::new(),
    };
    for check in &checks {
        scan.check_found(check);
    }
    by_line(scan.found, |found| found.node.start)
}
