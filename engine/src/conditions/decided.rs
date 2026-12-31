//! `decided-condition`: the conditions of a unit that what comes before them already decides.
use super::coercions::coercions_in;
use super::facts::effects::names_of;
use super::facts::solve::{Solver, has_models, relevant};
use super::facts::terms::term_of;
use super::facts::{Fact, Facts, joined};
use super::flow::arms::enum_constants;
use super::flow::names::shadowing::shadowed_names;
use super::flow::names::{integer_names, mutable_names, stable_names};
use super::flow::nested::lambda_statements;
use super::flow::sites::{Site, at_end, chain_operands, sites_in};
use super::flow::{Check, Flow, Scope, Tested, checks_of};
use super::node::{NodeMap, Tree, each, same, written};
use super::reading::equality::with_value_equality;
use super::reading::modelled;
use super::reading::types::declared_types;
use super::unit::{Language, Shared, Unit};
use crate::solver::Verdict;
use crate::typescript::rules::logic_terms::{Term, key};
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

fn flow_of(source: &Tree, unit: &Unit, shared: &Shared) -> (Tree, Flow) {
    let python = unit.language == Language::Python;
    let types = declared_types(source);
    let mut shadowed = shadowed_names(source);
    shadowed.extend(shared.defined.iter().cloned());
    let scope = Scope {
        integers: integer_names(source),
        loose_booleans: python,
        unbounded: python,
        kotlin: unit.language == Language::Kotlin,
        references: unit.language.is_jvm(),
        shadowed,
        enums: enum_constants(source, &types),
        types,
    };
    let tree = with_value_equality(source, &scope);
    let stable = stable_names(&tree);
    let mut mutable = mutable_names(&tree);
    mutable.retain(|name| !stable.contains(name));
    let flow = Flow {
        scope,
        mutable,
        stable,
        effects: Default::default(),
        seen: Default::default(),
    };
    (tree, flow)
}

/// The conditions of the unit's own statements, then of the lambdas that no statement holds.
fn unit_checks(tree: &Tree, flow: &Flow) -> Vec<Check> {
    let body = tree.children.iter().find(|child| child.is("block"));
    let mut checks = checks_of(body.map(|body| body.children.clone()).unwrap_or_default(), flow);
    let mut lambdas = Vec::new();
    each(tree, &mut |node| {
        if node.is("lambda") {
            lambdas.push(node);
        }
    });
    for lambda in lambdas {
        let is_new = !flow.seen.borrow().has(lambda);
        if is_new {
            flow.seen.borrow_mut().insert(lambda, ());
            checks.extend(checks_of(lambda_statements(lambda), flow));
        }
    }
    checks
}

fn terms(facts: &[Rc<Fact>]) -> Vec<&Term> {
    facts.iter().map(|fact| &fact.term).collect()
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
        let holds = node.value_is("&&");
        let mut known = facts.clone();
        let mut repeated = HashSet::new();
        for operand in chain_operands(node) {
            let text = self
                .term(&operand)
                .map_or_else(|| "none".to_string(), |term| key(&term));
            if repeated.insert(text) {
                self.check_condition(&operand, &known, Part::Operand);
            }
            let reason = || {
                format!(
                    "`{}` comes first in the same `{}`",
                    operand.or_text("the operand before it"),
                    written(node.value.as_ref())
                )
            };
            let told = joined(&known, self.flow.fact(&operand, holds, reason));
            known = self.flow.after(&told, [&operand]);
        }
    }

    /// What the arms before one say about it: none of them took the value.
    fn arm_facts(&self, earlier: &[Tree]) -> Facts {
        let mut facts = Facts::default();
        for arm in earlier {
            let reason = || {
                let taken = arm.or_text("its condition");
                format!("an earlier arm takes `{taken}` (line {})", arm.line())
            };
            facts = self
                .flow
                .after(&joined(&facts, self.flow.fact(arm, false, reason)), [arm]);
        }
        facts
    }

    fn check_found(&mut self, Check { tested, facts }: &Check) {
        let (root, sites) = match tested {
            Tested::Condition(node) => {
                let site = Site {
                    node: node.clone(),
                    extra: Facts::default(),
                    earlier: Vec::new(),
                };
                (node, vec![site])
            }
            Tested::Expression(node) => (node, sites_in(node, &self.flow)),
        };
        for Site { node, extra, earlier } in sites {
            let known = joined(facts, self.arm_facts(&earlier).iter().cloned());
            self.check_chain(&node, &joined(&known, extra.iter().cloned()));
        }
        for site in coercions_in(root, &self.flow) {
            let known = joined(facts, site.facts.iter().cloned());
            self.check(&site.node, Some(site.query), &known, Part::Value);
        }
    }
}

/// Stable by line; a finding without one stays where it is.
fn by_line(mut found: Vec<Found>) -> Vec<Found> {
    if found.iter().all(|found| found.node.start.is_some()) {
        found.sort_by_key(|found| found.node.start);
    }
    found
}

pub fn decided_conditions(unit: &Unit, shared: &Shared) -> Vec<Found> {
    let source = modelled(unit, shared);
    let (tree, flow) = flow_of(&source, unit, shared);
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
    by_line(scan.found)
}
