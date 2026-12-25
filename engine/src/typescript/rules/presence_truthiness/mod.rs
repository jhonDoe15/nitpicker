//! `no-presence-truthiness`: an optional string, boolean or type-parameter value is tested for truthiness as a
//! presence check (`if (name)`, `name && use(name)`, `name || fallback`, `.filter(Boolean)`), when the project
//! shows an empty string, `0` or `false` is a valid value there.
mod evidence;
mod falsy_sites;
mod sites;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use evidence::{Evidence, is_boolean_only, node_evidence_of, type_evidence_of};
use sites::{
    exits_at_end, filter_call, following_statements, is_empty_default, is_in_condition, is_parameter, is_reference,
    negated_operand, predicate_subject, source, uses_value,
};
use std::cell::RefCell;

const RULE: &str = "no-presence-truthiness";
const FORMS: &str = "Test presence with `!== undefined` or `!= null`, or default with `??`. An exception fits only when an empty string or `false` must take the same path as a missing value.";

struct Check<'c, 'a, 's, 'v> {
    types: &'c RefCell<Types>,
    scopes: &'c Scopes<'a, 's>,
    text: &'c str,
    found: Vec<(Node<'v>, String)>,
}

impl<'v> Check<'_, '_, '_, 'v> {
    /// `evidenceOf`.
    fn evidence_of(&self, node: Node) -> Option<Evidence> {
        if is_reference(node) {
            node_evidence_of(&mut self.types.borrow_mut(), node)
        } else {
            None
        }
    }

    fn report_presence(&mut self, test: Node<'v>, evidence: Evidence) {
        let value = source(self.text, test);
        self.found.push((
            test,
            format!(
                "`{value}` may be an empty string or `false`, which this test treats as missing ({}). {FORMS}",
                evidence.phrase()
            ),
        ));
    }

    /// `checkTest`: a test whose branch reads the tested value.
    fn check_test(&mut self, node: Node<'v>) {
        let (Some(test), Some(branch)) = (node.node("test"), node.node("consequent")) else {
            return;
        };
        let handled_elsewhere = is_parameter(self.scopes, test) && source(self.text, branch) == source(self.text, test);
        if handled_elsewhere || !uses_value(self.text, branch, test) {
            return;
        }
        if let Some(evidence) = self.evidence_of(test) {
            self.report_presence(test, evidence);
        }
    }

    /// `checkGuard`: `if (!value) return;` before statements that read the value.
    fn check_guard(&mut self, node: Node<'v>) {
        let Some(operand) = node.node("test").and_then(negated_operand) else {
            return;
        };
        let used_after = || {
            following_statements(node)
                .into_iter()
                .any(|statement| uses_value(self.text, statement, operand))
        };
        if !node.node("consequent").is_some_and(exits_at_end) || !used_after() {
            return;
        }
        if let Some(evidence) = self.evidence_of(operand) {
            self.report_presence(operand, evidence);
        }
    }

    fn is_plain_boolean_or(&self, left: Node, right: Node) -> bool {
        let mut types = self.types.borrow_mut();
        let mut boolean = |node: Node| {
            types
                .type_at(node.start(), node.end())
                .is_some_and(|kind| is_boolean_only(&mut types, &kind))
        };
        boolean(left) && boolean(right)
    }

    /// `checkFallback`: `value || fallback` outside a condition.
    fn check_fallback(&mut self, node: Node<'v>, left: Node<'v>, right: Node<'v>) {
        if is_empty_default(right) || is_in_condition(node) || is_parameter(self.scopes, left) {
            return;
        }
        if self.evidence_of(left).is_some() && !self.is_plain_boolean_or(left, right) {
            let (value, fallback) = (source(self.text, left), source(self.text, right));
            self.found.push((
                node,
                format!("`{value} || {fallback}` replaces an empty string or `false` too. {FORMS}"),
            ));
        }
    }

    fn check_logical(&mut self, node: Node<'v>) {
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
            return;
        };
        match node.text("operator").as_deref() {
            Some("||") => self.check_fallback(node, left, right),
            Some("&&") if uses_value(self.text, right, left) => {
                if let Some(evidence) = self.evidence_of(left) {
                    self.report_presence(left, evidence);
                }
            }
            _ => {}
        }
    }

    /// `elementEvidence`: by the element type of the array filtered with `Boolean`.
    fn element_evidence(&self, array: Node) -> Option<Evidence> {
        let mut types = self.types.borrow_mut();
        let kind = types.type_at(array.start(), array.end())?;
        let elements = types.number_index_type(&kind)?;
        type_evidence_of(&mut types, &elements)
    }

    fn predicate_evidence(&self, predicate: Node, array: Node) -> Option<Evidence> {
        if predicate.is("Identifier") {
            return if predicate.name().as_deref() == Some("Boolean") {
                self.element_evidence(array)
            } else {
                None
            };
        }
        self.evidence_of(predicate_subject(predicate)?)
    }

    fn check_filter(&mut self, node: Node<'v>) {
        let Some((array, predicate)) = filter_call(node) else {
            return;
        };
        if let Some(evidence) = self.predicate_evidence(predicate, array) {
            let predicate = source(self.text, predicate);
            self.found.push((
                node,
                format!("`.filter({predicate})` drops empty strings and `false` along with missing values ({}). Filter with `value !== undefined` or `value != null`; an exception fits only when they must be dropped too.", evidence.phrase()),
            ));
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
    let mut check = Check {
        types,
        scopes,
        text: context.file.text,
        found: Vec::new(),
    };
    for node in view.nodes() {
        match node.kind() {
            "ConditionalExpression" => check.check_test(node),
            "IfStatement" => {
                check.check_test(node);
                check.check_guard(node);
            }
            "LogicalExpression" => check.check_logical(node),
            "CallExpression" => check.check_filter(node),
            _ => {}
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (node, text) in check.found {
        context.report_range(RULE, node.start(), Some(node.end()), text);
    }
}
