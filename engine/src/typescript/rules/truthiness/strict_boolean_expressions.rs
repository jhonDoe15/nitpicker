//! `strict-boolean-expressions`: a condition whose type holds a number, a nullable number or enum, or a value of no
//! single kind, as typescript-eslint's rule finds them with the preset's options, then the preset's filter.
use super::calls::{asserted_argument, constrained, is_predicate_method_call, predicate_return_parts};
use super::fixes::predicate::explicit_return_type;
use super::fixes::suggestions;
use super::options::{
    ASYNC_PREDICATE, NO_STRICT_NULL_CHECK, Options, Problem, SETTING, is_strict_null_checks, options_of,
};
use super::report_filter::drops_by_syntax;
use super::variants::{constituents, report_type, variants};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;
use std::collections::HashSet;

const RULE: &str = "strict-boolean-expressions";
const TESTS: &[&str] = &[
    "ConditionalExpression",
    "DoWhileStatement",
    "ForStatement",
    "IfStatement",
    "WhileStatement",
];
const CONDITIONAL: &str = "conditional";
const PREDICATE: &str = "array predicate return type";

struct Found {
    node: u32,
    problem: Option<Problem>,
    predicate: bool,
    message: String,
}

struct Walk<'c, 'a, 's> {
    types: &'c RefCell<Types>,
    scopes: &'c Scopes<'a, 's>,
    options: Options,
    traversed: HashSet<u32>,
    found: Vec<Found>,
}

fn is_logical(node: Node) -> bool {
    node.is("LogicalExpression") && node.text("operator").as_deref() != Some("??")
}

fn is_untyped(types: &mut Types, node: Node) -> bool {
    types
        .type_at(node.start(), node.end())
        .is_some_and(|found| found.flags & type_flags::ANY_OR_UNKNOWN != 0)
}

impl Walk<'_, '_, '_> {
    fn report(&mut self, node: Node<'_>, problem: Option<Problem>, predicate: bool, message: String) {
        if problem.is_some_and(Problem::is_settled)
            || drops_by_syntax(node)
            || is_untyped(&mut self.types.borrow_mut(), node)
        {
            return;
        }
        self.found.push(Found {
            node: node.index,
            problem,
            predicate,
            message,
        });
    }

    fn check_node(&mut self, node: Node<'_>) {
        let problem = {
            let mut types = self.types.borrow_mut();
            let Some(found) = constrained(&mut types, node) else {
                types.refuse("no type for a condition");
                return;
            };
            let parts = constituents(&mut types, &found);
            report_type(variants(&mut types, &parts), &self.options)
        };
        if let Some(problem) = problem {
            self.report(node, Some(problem), false, problem.message(CONDITIONAL));
        }
    }

    fn traverse_node(&mut self, node: Node<'_>, is_condition: bool) {
        if !self.traversed.insert(node.index) {
            return;
        }
        if is_logical(node) {
            self.traverse_logical(node, is_condition);
            return;
        }
        if is_condition {
            self.check_node(node);
        }
    }

    fn traverse_logical(&mut self, node: Node<'_>, is_condition: bool) {
        if let Some(left) = node.node("left") {
            self.traverse_node(left, true);
        }
        if let Some(right) = node.node("right") {
            self.traverse_node(right, is_condition);
        }
    }

    fn check_predicate(&mut self, predicate: Node<'_>) {
        let function = predicate.is("ArrowFunctionExpression") || predicate.is("FunctionExpression");
        if function && predicate.flag("async") {
            self.report(predicate, None, true, ASYNC_PREDICATE.to_string());
            return;
        }
        let problem = {
            let mut types = self.types.borrow_mut();
            let parts = predicate_return_parts(&mut types, predicate);
            report_type(variants(&mut types, &parts), &self.options)
        };
        if let Some(problem) = problem {
            self.report(predicate, Some(problem), true, problem.message(PREDICATE));
        }
    }

    fn traverse_call(&mut self, call: Node<'_>) {
        let asserted = asserted_argument(&mut self.types.borrow_mut(), call);
        if let Some(argument) = asserted {
            self.traverse_node(argument, true);
        }
        if is_predicate_method_call(&mut self.types.borrow_mut(), self.scopes, call)
            && let Some(predicate) = call.nodes("arguments").first().copied()
        {
            self.check_predicate(predicate);
        }
    }

    fn visit(&mut self, node: Node<'_>) {
        if node.is("CallExpression") {
            self.traverse_call(node);
        } else if TESTS.contains(&node.kind()) {
            if let Some(test) = node.node("test") {
                self.traverse_node(test, true);
            }
        } else if is_logical(node) {
            self.traverse_logical(node, false);
        } else if node.is("UnaryExpression")
            && node.text("operator").as_deref() == Some("!")
            && let Some(argument) = node.node("argument")
        {
            self.traverse_node(argument, true);
        }
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let Some(options) = options_of(context.setting(SETTING)) else {
        types
            .borrow_mut()
            .refuse("unreadable options of strict-boolean-expressions");
        return;
    };
    let strict = is_strict_null_checks(&types.borrow().session.project.options);
    if !strict && !options.allow_rule_to_run_without_strict_null_checks_i_know_what_i_am_doing {
        context.report_before_first_line(RULE, NO_STRICT_NULL_CHECK.to_string());
    }
    let mut walk = Walk {
        types,
        scopes,
        options,
        traversed: HashSet::new(),
        found: Vec::new(),
    };
    for node in view.nodes() {
        walk.visit(node);
        if types.borrow().refused.is_some() {
            return;
        }
    }
    let found = std::mem::take(&mut walk.found);
    let offered: Vec<Fixes> = found
        .iter()
        .map(|found| offered(context, &mut types.borrow_mut(), view, found))
        .collect();
    if types.borrow().refused.is_some() {
        return;
    }
    for (found, fixes) in found.into_iter().zip(offered) {
        let node = view.at(found.node);
        context.report_fixing(RULE, (node.start(), Some(node.end())), found.message, &fixes);
    }
}

/// The suggestions of a report: on a condition, the forms that test it; on a predicate, those of an expression body
/// and the `boolean` return type.
fn offered(context: &Context, types: &mut Types, view: &View, found: &Found) -> Fixes {
    let node = view.at(found.node);
    let Some(problem) = found.problem else {
        return Fixes::default();
    };
    if !found.predicate {
        return Fixes {
            fix: Vec::new(),
            suggest: suggestions(context, types, node, problem),
        };
    }
    let function = node.is("ArrowFunctionExpression") || node.is("FunctionExpression");
    let mut suggest = Vec::new();
    if let Some(body) = node.node("body").filter(|body| function && !body.is("BlockStatement")) {
        suggest.extend(suggestions(context, types, body, problem));
    }
    if function {
        suggest.extend(explicit_return_type(context, node));
    }
    Fixes {
        fix: Vec::new(),
        suggest,
    }
}
