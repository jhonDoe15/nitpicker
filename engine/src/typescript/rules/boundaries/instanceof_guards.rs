//! `isNarrowedByInstanceof`: whether a node only runs once an `x instanceof SomeError` check has passed.
use crate::typescript::rules::patterns::syntax::callee_name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::constant_initializer;
use regex::Regex;
use std::sync::LazyLock;

static ERROR_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9A-Za-z_]*(?:Error|Exception)$").expect("pattern"));
const EXIT_STATEMENTS: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "ContinueStatement",
    "BreakStatement",
];

struct Guard<'a, 'v, 's> {
    scopes: &'v Scopes<'a, 's>,
    name: &'v str,
}

fn is_instanceof_of(expression: Node, name: &str) -> bool {
    let left = expression
        .node("left")
        .filter(|left| left.is("Identifier") && left.name().as_deref() == Some(name));
    let right = expression.node("right").and_then(callee_name_of).unwrap_or_default();
    expression.is("BinaryExpression")
        && expression.text("operator").as_deref() == Some("instanceof")
        && left.is_some()
        && ERROR_CLASS.is_match(&right)
}

fn operands_of<'v>(expression: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    let mut pending = vec![expression];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if current.is("LogicalExpression") && current.text("operator").as_deref() == Some(operator) {
            pending.extend(current.node("left").into_iter().chain(current.node("right")));
        }
    }
    pending
}

impl<'v> Guard<'_, 'v, '_> {
    fn is_instanceof_test(&self, expression: Node<'v>) -> bool {
        if is_instanceof_of(expression, self.name) {
            return true;
        }
        let initializer = expression
            .is("Identifier")
            .then(|| constant_initializer(self.scopes, expression))
            .flatten();
        initializer.is_some_and(|initializer| is_instanceof_of(initializer, self.name))
    }

    fn proves_instance(&self, expression: Node<'v>) -> bool {
        operands_of(expression, "&&")
            .into_iter()
            .any(|operand| self.is_instanceof_test(operand))
    }

    fn proves_not_instance(&self, expression: Node<'v>) -> bool {
        operands_of(expression, "||").into_iter().any(|operand| {
            let negated = operand.is("UnaryExpression") && operand.text("operator").as_deref() == Some("!");
            negated
                && operand
                    .node("argument")
                    .is_some_and(|argument| self.proves_instance(argument))
        })
    }

    fn is_earlier_exit_guard(&self, statement: Node<'v>) -> bool {
        statement.is("IfStatement")
            && statement.node("alternate").is_none()
            && statement
                .node("test")
                .is_some_and(|test| self.proves_not_instance(test))
            && statement.node("consequent").is_some_and(exits)
    }

    fn guards_child(&self, parent: Node<'v>, child: Node<'v>) -> bool {
        let test = parent.node("test");
        match parent.kind() {
            "LogicalExpression" if parent.node("right") == Some(child) => {
                let left = parent.node("left");
                match parent.text("operator").as_deref() {
                    Some("&&") => left.is_some_and(|left| self.proves_instance(left)),
                    Some("||") => left.is_some_and(|left| self.proves_not_instance(left)),
                    _ => false,
                }
            }
            "IfStatement" | "ConditionalExpression" => {
                if parent.node("consequent") == Some(child) {
                    return test.is_some_and(|test| self.proves_instance(test));
                }
                parent.node("alternate") == Some(child) && test.is_some_and(|test| self.proves_not_instance(test))
            }
            "SwitchCase" => {
                let discriminant = parent.parent().and_then(|switch| switch.node("discriminant"));
                let on_true = discriminant.is_some_and(|discriminant| {
                    discriminant.is("Literal") && discriminant.get("value") == Value::Bool(true)
                });
                parent.nodes("consequent").contains(&child)
                    && on_true
                    && test.is_some_and(|test| self.proves_instance(test))
            }
            _ => {
                let statements = match parent.get("body") {
                    Value::List(..) => parent.nodes("body"),
                    _ => Vec::new(),
                };
                let before = match statements.iter().position(|statement| *statement == child) {
                    Some(at) => &statements[..at],
                    None => &statements[..statements.len().saturating_sub(1)],
                };
                before.iter().any(|statement| self.is_earlier_exit_guard(*statement))
            }
        }
    }
}

fn exits(statement: Node) -> bool {
    let mut tail = statement;
    while tail.is("BlockStatement") {
        match tail.nodes("body").last() {
            Some(last) => tail = *last,
            None => break,
        }
    }
    EXIT_STATEMENTS.contains(&tail.kind())
}

/// `isNarrowedByInstanceof`.
pub fn is_narrowed_by_instanceof<'v>(scopes: &'v Scopes<'_, 'v>, node: Node<'v>, name: &'v str) -> bool {
    let guard = Guard { scopes, name };
    std::iter::once(node).chain(node.ancestors()).any(|current| {
        current
            .parent()
            .is_some_and(|parent| guard.guards_child(parent, current))
    })
}
