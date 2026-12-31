//! What the rules about conditions share: the flow through a unit, and the places in it that they look at.
use super::facts::{Facts, joined};
use super::flow::arms::enum_constants;
use super::flow::names::shadowing::shadowed_names;
use super::flow::names::{integer_names, mutable_names, stable_names};
use super::flow::nested::lambda_statements;
use super::flow::sites::{Site, sites_in};
use super::flow::{Check, Flow, Scope, Tested, checks_of};
use super::node::{Tree, each, written};
use super::reading::equality::with_value_equality;
use super::reading::types::declared_types;
use super::unit::{Language, Shared, Unit};
use crate::conditions::facts::terms::term_of;
use crate::typescript::rules::logic_terms::key;

/// What a rule makes of values that its language compares in more than one way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    /// Only what surely holds, so that a condition is decided for every value.
    Conditions,
    /// `==` compares values, as a slip is about the numbers.
    Numbers,
}

pub fn flow_of(source: &Tree, unit: &Unit, shared: &Shared, reading: Reading) -> (Tree, Flow) {
    let is_strict = reading == Reading::Conditions;
    let python = is_strict && unit.language == Language::Python;
    let types = declared_types(source);
    let mut shadowed = shadowed_names(source);
    shadowed.extend(shared.defined.iter().cloned());
    let scope = Scope {
        integers: integer_names(source),
        loose_booleans: python,
        unbounded: python,
        kotlin: unit.language == Language::Kotlin,
        references: is_strict && unit.language.is_jvm(),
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
pub fn unit_checks(tree: &Tree, flow: &Flow) -> Vec<Check> {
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

/// What the arms before one say about it: none of them took the value.
fn arm_facts(earlier: &[Tree], flow: &Flow) -> Facts {
    let mut facts = Facts::default();
    for arm in earlier {
        let reason = || {
            let taken = arm.or_text("its condition");
            format!("an earlier arm takes `{taken}` (line {})", arm.line())
        };
        facts = flow.after(&joined(&facts, flow.fact(arm, false, reason)), [arm]);
    }
    facts
}

/// The conditions of a check, each with what is known where it is tested.
pub fn sites_of(Check { tested, facts }: &Check, flow: &Flow) -> Vec<(Tree, Facts)> {
    let sites = match tested {
        Tested::Condition(node) => return vec![(node.clone(), facts.clone())],
        Tested::Expression(node) => sites_in(node, flow),
    };
    let known = |Site { node, extra, earlier }: Site| {
        let known = joined(facts, arm_facts(&earlier, flow).iter().cloned());
        (node, joined(&known, extra.iter().cloned()))
    };
    sites.into_iter().map(known).collect()
}

/// What tells an operand of a chain from one that says the same.
pub fn operand_key(operand: &Tree, flow: &Flow) -> String {
    term_of(operand, &flow.scope.terms()).map_or_else(|| "none".to_string(), |term| key(&term))
}

/// What is known after an operand of the chain ran and let the next one run.
pub fn after_operand(known: &Facts, chain: &Tree, operand: &Tree, flow: &Flow) -> Facts {
    let reason = || {
        format!(
            "`{}` comes first in the same `{}`",
            operand.or_text("the operand before it"),
            written(chain.value.as_ref())
        )
    };
    let told = joined(known, flow.fact(operand, chain.value_is("&&"), reason));
    flow.after(&told, [operand])
}

/// Stable by line; when one has no line, they stay as they are.
pub fn by_line<Found>(mut found: Vec<Found>, line: impl Fn(&Found) -> Option<i64>) -> Vec<Found> {
    if found.iter().all(|found| line(found).is_some()) {
        found.sort_by_key(line);
    }
    found
}
