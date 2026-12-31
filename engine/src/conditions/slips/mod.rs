//! `integer-slip`: operations on whole numbers that go wrong for values that can reach them.
mod candidates;
mod questions;
pub mod results;

use super::facts::effects::names_of;
use super::facts::solve::{Solver, relevant, terms};
use super::facts::{Fact, Facts};
use super::flow::sites::{at_end, chain_operands};
use super::flow::{Check, Flow, Tested};
use super::node::{Names, NodeMap, Tree, any};
use super::unit::{Language, Shared, Unit};
use super::walk::{Reading, after_operand, by_line, flow_of, operand_key, sites_of, unit_checks};
use crate::conditions::flow::names::parameters_of;
use candidates::{Candidate, Kind, candidates};
use questions::{question, size_bounds};
use std::collections::HashSet;
use std::rc::Rc;

pub struct Slip {
    pub node: Tree,
    pub subject: String,
    pub fix: &'static str,
}

struct Scan<'u> {
    unit: &'u Unit,
    flow: Flow,
    /// The parameters that keep the value they were given.
    parameters: Names,
    solver: Solver,
    probed: NodeMap<()>,
    slips: Vec<Slip>,
}

/// Whether the value rests on a local, whose values the parameters do not give away.
fn reads_local(node: &Tree, parameters: &Names) -> bool {
    if node.is_bound() && !node.value.as_ref().is_some_and(|name| parameters.contains(name)) {
        return true;
    }
    let is_arithmetic = matches!(node.kind, "binary" | "unary" | "conditional" | "expression")
        || (node.is("call") && node.width.is_some() && node.model.is_none());
    is_arithmetic && node.children.iter().any(|child| reads_local(child, parameters))
}

impl Scan<'_> {
    fn is_applicable(&self, candidate: &Candidate) -> bool {
        let reads = |node: &Tree| reads_local(node, &self.parameters);
        match &candidate.kind {
            Kind::Remainder { dividend } => {
                let is_parameter = dividend
                    .value
                    .as_ref()
                    .is_some_and(|name| self.parameters.contains(name));
                self.unit.language != Language::Java && is_parameter && !reads(dividend)
            }
            Kind::Absolute { argument, .. } => !reads(argument),
            Kind::Difference { difference, .. } | Kind::Comparer { difference } => {
                !difference.children.iter().any(reads)
            }
        }
    }

    fn slip(&mut self, candidate: &Candidate, facts: &[Rc<Fact>]) -> Option<Slip> {
        let go = self.unit.language == Language::Go;
        let asked = question(candidate, go, &self.flow.scope.terms())?;
        let mut bounds = Vec::new();
        if go {
            size_bounds(&asked.holds, &mut bounds);
        }
        let mut known = terms(facts);
        known.extend(&bounds);
        let found = self.solver.counterexample(&known, &asked.holds, !bounds.is_empty())?;
        Some(Slip {
            node: candidate.node.clone(),
            subject: (asked.subject)(&found),
            fix: asked.fix,
        })
    }

    fn probe(&mut self, root: &Tree, facts: &Facts) {
        let new: Vec<Candidate> = candidates(root, &self.unit.name)
            .into_iter()
            .filter(|candidate| self.is_applicable(candidate) && !self.probed.has(&candidate.node))
            .collect();
        if new.is_empty() {
            return;
        }
        let known = relevant(facts, names_of(root));
        for candidate in &new {
            self.probed.insert(&candidate.node, ());
        }
        for candidate in &new {
            let slip = self.slip(candidate, &known);
            self.slips.extend(slip);
        }
    }

    fn probe_chain(&mut self, node: &Tree, facts: &Facts) {
        self.probe(node, &at_end(node, facts, &self.flow));
        if !node.is_chain() {
            return;
        }
        let mut known = facts.clone();
        let mut repeated = HashSet::new();
        for operand in chain_operands(node) {
            if repeated.insert(operand_key(&operand, &self.flow)) {
                self.probe(&operand, &at_end(&operand, &known, &self.flow));
            }
            known = after_operand(&known, node, &operand, &self.flow);
        }
    }

    fn probe_found(&mut self, check: &Check) {
        if let Tested::Expression(root) = &check.tested {
            self.probe(root, &check.facts);
        }
        for (node, known) in sites_of(check, &self.flow) {
            self.probe_chain(&node, &known);
        }
    }
}

/// Whether the tree holds anything a slip can be made of, so that most units need not be followed.
fn may_slip(tree: &Tree) -> bool {
    any(tree, &|node| {
        node.width.is_some() && (node.value_is("-") || node.value_is("%") || node.operation == Some("abs"))
            || node.value_is("%")
    })
}

pub fn integer_slips(source: &Tree, unit: &Unit, shared: &Shared) -> Vec<Slip> {
    if !matches!(unit.language, Language::Java | Language::Kotlin | Language::Go) || !may_slip(source) {
        return Vec::new();
    }
    let (tree, flow) = flow_of(source, unit, shared, Reading::Numbers);
    let checks = unit_checks(&tree, &flow);
    let mut scan = Scan {
        unit,
        parameters: parameters_of(&tree),
        flow,
        solver: Solver::default(),
        probed: NodeMap::default(),
        slips: Vec::new(),
    };
    for check in &checks {
        scan.probe_found(check);
    }
    by_line(scan.slips, |slip| slip.node.start)
}
