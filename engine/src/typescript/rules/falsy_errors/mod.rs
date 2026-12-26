//! `no-falsy-error-check`: a caught error or a rejection reason tested by truthiness, or by `typeof x === 'object'`
//! without a null check. An `error` or `cause` property of type `unknown` counts as one too, and one of type `any`
//! on an object whose own type is known.
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::is_identifier_in;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::type_flags;
use std::borrow::Cow;

const RULE: &str = "no-falsy-error-check";
const TRUTHINESS: &str = "`{name}` is a thrown or rejected value, and code can throw `undefined`, `null`, `0` or `''`, so testing it by truthiness treats that failure as no error. Track presence separately (a flag), test `!== undefined` when undefined means no error by contract, or use `'cause' in error`. An exception fits only when a falsy value must count as no error.";
const TYPEOF_OBJECT: &str = "`typeof {name} === 'object'` is also true for `null`, so a thrown `null` passes as an object. Add `{name} !== null` to the test.";
const EQUALITIES: [&str; 4] = ["===", "!==", "==", "!="];
const SCOPES: [&str; 4] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "Program",
];
const LOGGERS: [&str; 2] = ["console", "logger"];

fn operator(node: Node) -> Option<String> {
    node.text("operator").map(Cow::into_owned)
}

fn is_not(node: Node) -> bool {
    node.is("UnaryExpression") && operator(node).as_deref() == Some("!")
}

fn is_rejection_handler(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let name = callee
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name());
    let arguments = call.list("arguments");
    match name.as_deref() {
        Some("catch") => arguments.first().copied().flatten() == Some(function),
        Some("then") => arguments.get(1).copied().flatten() == Some(function),
        _ => false,
    }
}

fn is_loose_annotation(identifier: Node) -> bool {
    let annotation = identifier
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"));
    annotation.is_none_or(|annotation| annotation.is("TSUnknownKeyword") || annotation.is("TSAnyKeyword"))
}

/// `isCaughtValue`: a `catch (error)` parameter, or the first parameter of a `.catch()` or `.then(_, onRejected)`
/// callback with no annotation or an `unknown`/`any` one.
fn is_caught_value(scopes: &Scopes, node: Node) -> bool {
    let definitions = defs(scopes, node);
    let Some(definition) = definitions
        .first()
        .filter(|definition| definition.name.is("Identifier"))
    else {
        return false;
    };
    if definition.kind == DefKind::CatchClause {
        return definition.node.node("param") == Some(definition.name);
    }
    let owner = definition.node;
    definition.kind == DefKind::Parameter
        && (owner.is("FunctionExpression") || owner.is("ArrowFunctionExpression"))
        && owner.list("params").first().copied().flatten() == Some(definition.name)
        && is_rejection_handler(owner)
        && is_loose_annotation(definition.name)
}

/// `isUntypedErrorProperty`.
fn is_untyped_error_property(scopes: &Scopes, node: Node) -> bool {
    let named = node.is("MemberExpression")
        && !node.flag("computed")
        && node
            .node("property")
            .is_some_and(|property| is_identifier_in(Some(property), &["error", "cause"]));
    let Some(object) = node.node("object").filter(|_| named) else {
        return false;
    };
    let has = |node: Node, flag: u32| {
        scopes
            .ask(|types| types.type_at(node.start(), node.end()))
            .is_some_and(|kind| kind.flags & flag != 0)
    };
    has(node, type_flags::UNKNOWN) || (has(node, type_flags::ANY) && !has(object, type_flags::ANY))
}

fn is_source(scopes: &Scopes, node: Node) -> bool {
    if node.is("Identifier") {
        is_caught_value(scopes, node)
    } else {
        is_untyped_error_property(scopes, node)
    }
}

fn without_negation(node: Node) -> Node {
    let mut current = node;
    loop {
        if current.is("ChainExpression") {
            return current.node("expression").unwrap_or(current);
        }
        if !is_not(current) {
            return current;
        }
        match current.node("argument") {
            Some(argument) => current = argument,
            None => return current,
        }
    }
}

struct Check<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'a str,
    found: Vec<(u32, u32, String)>,
}

impl<'s> Check<'_, '_, 's> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn plain(&self, node: Node) -> String {
        self.source(node).replace("?.", ".")
    }

    fn report(&mut self, node: Node, template: &str, name: Node) {
        let message = template.replace("{name}", self.source(name));
        self.found.push((node.start(), node.end(), message));
    }

    fn dereferences(&self, branches: &[Option<Node<'s>>], text: &str) -> bool {
        branches.iter().flatten().any(|branch| {
            std::iter::once(*branch).chain(branch.subtree()).any(|node| {
                node.is("MemberExpression") && node.node("object").is_some_and(|object| self.plain(object) == text)
            })
        })
    }

    fn check_test(&mut self, test: Option<Node<'s>>, branches: &[Option<Node<'s>>]) {
        let Some(test) = test else { return };
        let target = without_negation(test);
        if !self.dereferences(branches, &self.plain(target)) && is_source(self.scopes, target) {
            self.report(target, TRUTHINESS, target);
        }
    }

    fn check_fallback(&mut self, node: Node<'s>) {
        let named = operator(node).as_deref() == Some("||")
            && node
                .node("right")
                .is_some_and(|right| right.is("MemberExpression") || right.is("Identifier"));
        if let Some(left) = node
            .node("left")
            .filter(|left| named && is_untyped_error_property(self.scopes, *left))
        {
            self.report(left, TRUTHINESS, left);
        }
    }

    fn check_coercion(&mut self, node: Node<'s>) {
        let Some(inner) = node.node("argument").filter(|inner| is_not(*inner)) else {
            return;
        };
        let parent = node.parent();
        let test_position = parent.is_some_and(|parent| {
            is_not(parent)
                || (matches!(
                    parent.kind(),
                    "IfStatement" | "WhileStatement" | "ConditionalExpression"
                ) && parent.node("test") == Some(node))
        });
        let target = without_negation(inner);
        if !test_position && is_source(self.scopes, target) {
            self.report(target, TRUTHINESS, target);
        }
    }

    fn guards(&self, node: Node, text: &str) -> bool {
        let sides = || node.node("left").into_iter().chain(node.node("right"));
        let operator = operator(node).unwrap_or_default();
        if node.is("BinaryExpression") {
            if operator == "instanceof" {
                return node.node("left").is_some_and(|left| self.plain(left) == text);
            }
            let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
                return false;
            };
            return EQUALITIES.contains(&operator.as_str())
                && ((is_null_literal(right) && self.plain(left) == text)
                    || (is_null_literal(left) && self.plain(right) == text));
        }
        node.is("LogicalExpression") && operator == "&&" && sides().any(|side| self.plain(side) == text)
    }

    fn has_null_guard(&self, from: Node, value: Node) -> bool {
        let scope = std::iter::once(from)
            .chain(from.ancestors())
            .find(|node| SCOPES.contains(&node.kind()) || node.parent().is_none())
            .unwrap_or(from);
        let text = self.plain(value);
        std::iter::once(scope)
            .chain(scope.subtree())
            .any(|node| self.guards(node, &text))
    }

    fn check_typeof(&mut self, node: Node<'s>) {
        let Some(comparison) = node.parent().filter(|parent| {
            parent.is("BinaryExpression") && EQUALITIES.contains(&operator(*parent).unwrap_or_default().as_str())
        }) else {
            return;
        };
        let other = if comparison.node("left") == Some(node) {
            comparison.node("right")
        } else {
            comparison.node("left")
        };
        let Some(argument) = node.node("argument") else { return };
        let object = other.is_some_and(|other| {
            other.is("Literal")
                && other.text("value").as_deref() == Some("object")
                && matches!(
                    other.get("value"),
                    crate::typescript::rules::support::view::Value::Text(..)
                )
        });
        if object && !self.has_null_guard(node, argument) && is_source(self.scopes, argument) {
            self.report(node, TYPEOF_OBJECT, argument);
        }
    }
}

fn is_null_literal(node: Node) -> bool {
    node.is("Literal") && node.text("raw").as_deref() == Some("null")
}

fn logger_root(statement: Node) -> Option<Node> {
    let call = statement
        .node("expression")
        .filter(|expression| statement.is("ExpressionStatement") && expression.is("CallExpression"))?;
    let mut current = call.node("callee")?;
    while current.is("MemberExpression") {
        current = current.node("object")?;
    }
    Some(current)
}

fn only_logs(branch: Node) -> bool {
    let statements = if branch.is("BlockStatement") {
        branch.nodes("body")
    } else {
        vec![branch]
    };
    !statements.is_empty()
        && statements.iter().all(|statement| {
            logger_root(*statement).is_some_and(|root| {
                root.is("Identifier") && root.name().is_some_and(|name| LOGGERS.contains(&name.as_ref()))
            })
        })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut check = Check {
        scopes,
        text: context.file.text,
        found: Vec::new(),
    };
    for node in view.nodes() {
        match node.kind() {
            "IfStatement" => {
                let alternate = node.node("alternate");
                if alternate.is_none() && node.node("consequent").is_some_and(only_logs) {
                    continue;
                }
                check.check_test(node.node("test"), &[node.node("consequent"), alternate]);
            }
            "WhileStatement" => check.check_test(node.node("test"), &[node.node("body")]),
            "ConditionalExpression" => {
                check.check_test(node.node("test"), &[node.node("consequent"), node.node("alternate")]);
            }
            "LogicalExpression" => check.check_fallback(node),
            "UnaryExpression" if is_not(node) => check.check_coercion(node),
            "UnaryExpression" if operator(node).as_deref() == Some("typeof") => check.check_typeof(node),
            _ => {}
        }
    }
    for (start, end, message) in check.found {
        context.report_range(RULE, start, Some(end), message);
    }
}
