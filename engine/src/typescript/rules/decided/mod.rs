//! `no-decided-condition`: a condition that the guards before it in the same function already decide, proved
//! with the solver over the facts that hold there (enclosing `if`s, guard clauses, loop tests, `switch` arms,
//! assertions, assignments of constants, earlier operands of the same `&&`/`||`).
pub mod built;
mod coercions;
mod effects;
pub mod facts;
mod flow;
pub mod helpers;
mod places;
pub mod scan;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use built::{Built, helper_note};
use facts::{Fact, deciding_fact, reason_or_default, relevant_facts, verdict_of};
use flow::Check;
use flow::sites::CoercionSite;
use scan::{Scan, outside_functions};
use std::collections::HashSet;

const RULE: &str = "no-decided-condition";
const REFERENCES: [&str; 4] = ["Identifier", "MemberExpression", "ChainExpression", "ThisExpression"];

fn message(id: &str, condition: &str, reason: &str) -> String {
    match id {
        "alwaysTrue" => format!(
            "`{condition}` is always true here: {reason}. Remove the check, or fix the condition that was meant."
        ),
        "alwaysFalse" => format!(
            "`{condition}` is always false here: {reason}, so the code it guards never runs. Remove it, or fix the condition that was meant."
        ),
        "coercionTrue" => format!(
            "`{condition}` is always true here: {reason}. Use the value itself, or fix the test that was meant."
        ),
        _ => format!("`{condition}` is always false here: {reason}. Use `false`, or fix the test that was meant."),
    }
}

fn is_nullish(node: Node) -> bool {
    (node.is("Literal") && node.text("raw").as_deref() == Some("null"))
        || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
}

/// `isNarrowingTest`: a truthiness test of one reference, or one compared with `null` or `undefined`.
fn is_narrowing_test(node: Node) -> bool {
    let mut test = node;
    while test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!") {
        let Some(inner) = test.node("argument") else { break };
        test = inner;
    }
    if REFERENCES.contains(&test.kind()) {
        return true;
    }
    if !test.is("BinaryExpression") || !matches!(test.text("operator").as_deref(), Some("===" | "!==" | "==" | "!=")) {
        return false;
    }
    let sides: Vec<Node> = [test.node("left"), test.node("right")].into_iter().flatten().collect();
    sides.iter().any(|side| is_nullish(*side)) && sides.iter().any(|side| REFERENCES.contains(&side.kind()))
}

fn is_value_read(node: Node) -> bool {
    if !node.is("Identifier") && !node.is("MemberExpression") {
        return false;
    }
    let Some(parent) = node.parent() else { return true };
    let is_object = parent.is("MemberExpression") && parent.node("object") == Some(node);
    let is_property =
        parent.is("MemberExpression") && parent.node("property") == Some(node) && !parent.flag("computed");
    let is_callee = parent.is("CallExpression") && parent.node("callee") == Some(node);
    !(is_object || is_property || is_callee)
}

fn chain_operands(chain: Node) -> Vec<Node> {
    let operator = chain.text("operator");
    let continues = |node: Node| node.is("LogicalExpression") && node.text("operator") == operator;
    let mut found = Vec::new();
    let mut pending = vec![chain];
    while let Some(node) = pending.pop() {
        if continues(node) {
            pending.extend([node.node("right"), node.node("left")].into_iter().flatten());
        } else {
            found.push(node);
        }
    }
    found
}

fn joined(first: &[Fact], second: &[Fact]) -> Vec<Fact> {
    first.iter().chain(second).cloned().collect()
}

/// A property read by name (`a.b`, `a["b"]`) that is not called.
fn is_read_of_property(node: Node) -> bool {
    if !node.is("MemberExpression") {
        return false;
    }
    let named = !node.flag("computed") || node.node("property").is_some_and(|property| property.is("Literal"));
    let callee = node
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(node));
    named && !callee
}

impl<'s> Scan<'s, '_> {
    pub fn report(&self, node: Node, id: &str, condition: &str, reason: &str) {
        self.found
            .borrow_mut()
            .push((node.start(), node.end(), message(id, condition, reason)));
    }

    fn is_narrowed(&self, node: Node) -> bool {
        outside_functions(node)
            .into_iter()
            .filter(|read| is_value_read(*read))
            .all(|read| !self.is_union(read))
    }

    fn reason_for(facts: &[Fact], query: &Built, verdict: bool) -> String {
        let (reason, deciding) = deciding_fact(facts, query, verdict);
        let note = match &deciding {
            Some(known) => helper_note(&[query, &known.built]),
            None => helper_note(&[query]),
        };
        format!("{}{note}", reason_or_default(reason))
    }

    /// `check`: reports the condition when the facts decide it.
    fn check(&self, node: Node<'s>, facts: &[Fact]) -> bool {
        if self.reported.borrow().contains(&node.index) {
            return true;
        }
        if is_narrowing_test(node) {
            return false;
        }
        let condition = self.condition(node);
        let query = &condition.built;
        let known = self.facts_at_end(node, relevant_facts(facts, &condition.names));
        let Some(verdict) = verdict_of(&known, query) else {
            return false;
        };
        if !self.is_narrowed(node) {
            return false;
        }
        self.reported.borrow_mut().insert(node.index);
        let reason = Self::reason_for(&known, query, verdict);
        self.report(
            node,
            if verdict { "alwaysTrue" } else { "alwaysFalse" },
            self.text(node),
            &reason,
        );
        true
    }

    fn check_chain(&self, node: Node<'s>, facts: &[Fact]) {
        if self.check(node, facts) || !node.is("LogicalExpression") {
            return;
        }
        let operator = node.text("operator").unwrap_or_default().into_owned();
        let mut left: Vec<Fact> = facts.to_vec();
        let mut repeated: HashSet<String> = HashSet::new();
        for operand in chain_operands(node) {
            let key = self.condition(operand).built.key();
            if !repeated.contains(&key) {
                self.check(operand, &left);
            }
            repeated.insert(key);
            let reason = format!("`{}` comes first in the same `{operator}`", self.text(operand));
            left.push(self.fact(operand, operator == "&&", Some(reason)));
            left = self.after_running_all(&left, &[Some(operand)]);
        }
    }

    fn check_coercion(&self, site: &CoercionSite<'s>, facts: &[Fact]) {
        let condition = self.condition(site.operand);
        let known = relevant_facts(&joined(facts, &self.coercion_guard_facts(site)), &condition.names);
        let query = &condition.built;
        let Some(verdict) = verdict_of(&known, query) else {
            return;
        };
        if !self.is_narrowed(site.operand) {
            return;
        }
        let reason = Self::reason_for(&known, query, verdict);
        self.report(
            site.node,
            if verdict { "coercionTrue" } else { "coercionFalse" },
            self.text(site.node),
            &reason,
        );
    }

    fn analyze(&self, statements: Vec<Node<'s>>, initial: &[Fact]) {
        for found in self.condition_checks(statements) {
            match found {
                Check::Label(mut label) => {
                    label.facts = joined(initial, &label.facts);
                    self.check_label(&label);
                }
                Check::Condition(condition, facts) => {
                    let facts = joined(initial, &facts);
                    self.check_chain(condition, &facts);
                    for site in flow::sites::coercion_sites(self.places(), condition) {
                        self.check_coercion(&site, &facts);
                    }
                }
                Check::Expression(expression, facts) => {
                    let facts = joined(initial, &facts);
                    for site in self.sites_in(expression) {
                        self.check_chain(site.node, &joined(&facts, &site.extra));
                    }
                    for site in flow::sites::coercion_sites(self.places(), expression) {
                        self.check_coercion(&site, &facts);
                    }
                }
            }
        }
    }

    fn analyze_function(&self, function: Node<'s>) {
        let facts = self.captured.borrow().get(&function.index).cloned().unwrap_or_default();
        let Some(body) = function.node("body") else { return };
        if body.is("BlockStatement") {
            self.analyze(body.nodes("body"), &facts);
            return;
        }
        self.record_captures(&[body], &facts);
        for site in self.sites_in(body) {
            self.check_chain(site.node, &joined(&facts, &site.extra));
        }
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    if types.borrow().refused.is_some() {
        return;
    }
    let scan = Scan::new(view, scopes, context.semantic, context.file, Some(types));
    if scan.places().is_empty() {
        return;
    }
    for node in view.nodes() {
        if node.is("Program") {
            scan.analyze(node.nodes("body"), &[]);
        } else if is_function(node) && scan.places().any_in(node) {
            scan.analyze_function(node);
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    let found = scan.found.into_inner();
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
