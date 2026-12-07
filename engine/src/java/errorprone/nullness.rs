//! A small stand-in for Error Prone's nullness dataflow: whether an expression is certain to be non-null where it is
//! compared. The answer is a proof, never a guess: `false` means "not proved", and the caller hands the file back to
//! Error Prone, since the real dataflow may still know better (fields, reassigned variables, assertions, lambdas).
use super::Context;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

fn is_null(node: Node) -> bool {
    node.kind() == "null_literal"
}

fn operator<'c>(context: &'c Context, binary: Node) -> Option<&'c str> {
    binary.child_by_field_name("operator").map(|operator| context.text(operator))
}

/// The tests of the condition that hold when it is true (`all`) or when it is false (`!all`): `key != null` or `key == null`.
fn tests_hold(context: &Context, condition: Node, key: &str, nonnull_when_true: bool) -> bool {
    let condition = unwrap(condition);
    if condition.kind() == "unary_expression" && condition.child(0).is_some_and(|sign| sign.kind() == "!") {
        return condition.named_child(0).is_some_and(|inner| tests_hold(context, inner, key, !nonnull_when_true));
    }
    if condition.kind() == "instanceof_expression" {
        return nonnull_when_true && condition.named_child(0).is_some_and(|left| context.text(left) == key);
    }
    if condition.kind() != "binary_expression" {
        return false;
    }
    let (Some(left), Some(right), Some(own)) = (condition.child_by_field_name("left"), condition.child_by_field_name("right"), operator(context, condition)) else { return false };
    let joined = if nonnull_when_true { "&&" } else { "||" };
    if own == joined {
        return tests_hold(context, left, key, nonnull_when_true) || tests_hold(context, right, key, nonnull_when_true);
    }
    let wanted = if nonnull_when_true { "!=" } else { "==" };
    own == wanted && ((context.text(left) == key && is_null(right)) || (context.text(right) == key && is_null(left)))
}

fn exits(node: Node) -> bool {
    match node.kind() {
        "return_statement" | "throw_statement" | "continue_statement" | "break_statement" => true,
        "block" => named_children(node).into_iter().rev().find(|part| !part.kind().ends_with("comment")).is_some_and(exits),
        _ => false,
    }
}

fn derefs(context: &Context, node: Node, key: &str) -> bool {
    match node.kind() {
        "lambda_expression" | "class_body" | "switch_expression" | "ternary_expression" | "assert_statement" => false,
        "field_access" if node.child_by_field_name("object").is_some_and(|object| context.text(object) == key) => true,
        "method_invocation" if node.child_by_field_name("object").is_some_and(|object| context.text(object) == key) => true,
        "array_access" if node.child_by_field_name("array").is_some_and(|array| context.text(array) == key) => true,
        "binary_expression" if matches!(operator(context, node), Some("&&" | "||")) => node.child_by_field_name("left").is_some_and(|left| derefs(context, left, key)),
        "if_statement" | "while_statement" | "for_statement" | "enhanced_for_statement" | "do_statement" | "try_statement" | "block" | "switch_statement" | "labeled_statement" => {
            let first = if node.kind() == "do_statement" { None } else { node.child_by_field_name("condition").or_else(|| node.child_by_field_name("value")) };
            first.is_some_and(|condition| derefs(context, condition, key))
        }
        _ => children(node).into_iter().any(|part| derefs(context, part, key)),
    }
}

/// The methods whose first argument the dataflow knows to be non-null once they return (`REQUIRED_NON_NULL_PARAMETERS`).
fn requires_non_null(context: &Context, call: Node) -> bool {
    context.resolver.resolve_call(call).is_some_and(|resolved| {
        matches!(
            (resolved.declaring.as_str(), resolved.method.name.as_str()),
            ("java.util.Objects", "requireNonNull") | ("com.google.common.base.Preconditions", "checkNotNull") | ("com.google.common.base.Verify", "verifyNotNull")
        )
    })
}

fn checks_after(context: &Context, statement: Node, key: &str) -> bool {
    match statement.kind() {
        "if_statement" => {
            let guard = statement.child_by_field_name("condition").is_some_and(|condition| tests_hold(context, condition, key, false));
            guard && statement.child_by_field_name("consequence").is_some_and(exits) && statement.child_by_field_name("alternative").is_none()
        }
        "expression_statement" => named_children(statement).into_iter().any(|call| {
            call.kind() == "method_invocation"
                && requires_non_null(context, call)
                && call.child_by_field_name("arguments").and_then(|list| list.named_child(0)).is_some_and(|first| context.text(first) == key)
        }),
        _ => false,
    }
}

fn assigns(context: &Context, statement: Node, key: &str) -> bool {
    let mut found = false;
    crate::engine::source::walk(statement, |part| {
        found |= match part.kind() {
            "assignment_expression" => part.child_by_field_name("left").is_some_and(|left| context.text(left) == key),
            "variable_declarator" => part.child_by_field_name("name").is_some_and(|name| context.text(name) == key),
            _ => false,
        };
    });
    found
}

fn fresh(node: Node) -> bool {
    matches!(unwrap(node).kind(), "object_creation_expression" | "string_literal" | "array_creation_expression" | "this")
}

fn assigns_fresh(context: &Context, statement: Node, key: &str) -> bool {
    named_children(statement).into_iter().chain(std::iter::once(statement)).any(|part| match part.kind() {
        "assignment_expression" => part.child_by_field_name("left").is_some_and(|left| context.text(left) == key) && part.child_by_field_name("right").is_some_and(fresh),
        "variable_declarator" => part.child_by_field_name("name").is_some_and(|name| context.text(name) == key) && part.child_by_field_name("value").is_some_and(fresh),
        "local_variable_declaration" => children(part).into_iter().any(|inner| inner.kind() == "variable_declarator" && assigns_fresh(context, inner, key)),
        _ => false,
    })
}

/// `Integer.valueOf(...)` and the other boxing methods never return null.
fn boxing(context: &Context, call: Node) -> bool {
    const WRAPPERS: [&str; 8] = ["java.lang.Integer", "java.lang.Long", "java.lang.Short", "java.lang.Byte", "java.lang.Character", "java.lang.Boolean", "java.lang.Float", "java.lang.Double"];
    call.child_by_field_name("name").is_some_and(|name| context.text(name) == "valueOf")
        && context.resolver.resolve_call(call).is_some_and(|resolved| resolved.method.is_static && WRAPPERS.contains(&resolved.declaring.as_str()))
}

/// Expressions whose value is non-null whatever the flow: `new`, a literal, `this`, an array, a class literal, a string
/// concatenation, a boxing `valueOf`, or a compile-time constant.
fn non_null_shape(context: &Context, expression: Node) -> bool {
    let expression = unwrap(expression);
    match expression.kind() {
        "method_invocation" => boxing(context, expression),
        "identifier" | "field_access" => context.resolver.constant_string(expression).is_some(),
        kind => fresh(expression) || matches!(kind, "binary_expression" | "class_literal" | "text_block"),
    }
}

/// The nearest enclosing body that has a dataflow of its own: a method, a constructor, a lambda, an initializer, a class.
fn owner(node: Node) -> Option<Node> {
    crate::engine::source::ancestor(
        node,
        &["method_declaration", "constructor_declaration", "compact_constructor_declaration", "lambda_expression", "static_initializer", "class_body"],
    )
}

/// Whether nothing assigns the name inside the body that owns its declaration (a declaration with a value is no assignment).
fn never_assigned(context: &Context, body: Node, key: &str) -> bool {
    let mut assigned = false;
    crate::engine::source::walk(body, |part| {
        let target = match part.kind() {
            "assignment_expression" => part.child_by_field_name("left"),
            "update_expression" => part.named_child(0),
            _ => None,
        };
        assigned |= target.is_some_and(|target| context.text(unwrap(target)) == key);
    });
    !assigned
}

/// Whether the expression is certain to be non-null at its place, as the dataflow of Error Prone 2.50.0 would say.
/// Beyond the shapes of `non_null_shape` that holds for a `static final` field of this file with a non-null initializer
/// (the dataflow reads those initializers, but not those of instance fields), and for a local variable or a method
/// parameter that is never reassigned, is read in the body that declares it, and is proved by its initializer, a null
/// test around it or an earlier dereference. Fields, other variables and every other expression are not proved.
pub fn certain_non_null(context: &Context, expression: Node) -> bool {
    let expression = unwrap(expression);
    if non_null_shape(context, expression) {
        return true;
    }
    if expression.kind() != "identifier" {
        return false;
    }
    let key = context.text(expression);
    match super::vars::named(context, expression) {
        Some(super::vars::Named::Variable(declarator)) => {
            let Some(declaration) = parent(declarator) else { return false };
            match declaration.kind() {
                "field_declaration" => static_final_non_null(context, declaration, declarator),
                "local_variable_declaration" => {
                    let Some(body) = owner(declarator).filter(|body| owner(expression).is_some_and(|here| here.id() == body.id())) else { return false };
                    never_assigned(context, body, key)
                        && (declarator.child_by_field_name("value").is_some_and(|value| non_null_shape(context, value)) || proved_by_flow(context, expression, key))
                }
                _ => false,
            }
        }
        Some(super::vars::Named::Other(parameter)) => {
            let method = parent(parameter).and_then(parent).filter(|method| matches!(method.kind(), "method_declaration" | "constructor_declaration"));
            let Some(method) = method.filter(|_| parameter.kind() == "formal_parameter") else { return false };
            owner(expression).is_some_and(|here| here.id() == method.id()) && never_assigned(context, method, key) && proved_by_flow(context, expression, key)
        }
        None => false,
    }
}

/// A `static final` field whose initializer, in this file, is a new object, an array or a non-null literal.
fn static_final_non_null(context: &Context, declaration: Node, declarator: Node) -> bool {
    crate::java::helpers::has_modifier(declaration, "static")
        && crate::java::helpers::has_modifier(declaration, "final")
        && declarator.child_by_field_name("value").is_some_and(|value| {
            let value = unwrap(value);
            non_null_shape(context, value) || (value.kind().ends_with("_literal") && value.kind() != "null_literal")
        })
}

/// Whether a null test around the name, or an earlier statement that dereferences it or rejects null, holds on every path
/// to the use. The variable is never reassigned, so a test cannot be undone on the way.
fn proved_by_flow(context: &Context, expression: Node, key: &str) -> bool {
    let mut inner = expression;
    while let Some(holder) = parent(inner) {
        let side = |name: &str| holder.child_by_field_name(name) == Some(inner);
        let proven = match holder.kind() {
            "binary_expression" if side("right") => {
                let own = operator(context, holder);
                let left = holder.child_by_field_name("left");
                left.is_some_and(|left| match own {
                    Some("&&") => tests_hold(context, left, key, true) || derefs(context, left, key),
                    Some("||") => tests_hold(context, left, key, false) || derefs(context, left, key),
                    _ => derefs(context, left, key),
                })
            }
            "ternary_expression" => {
                let condition = holder.child_by_field_name("condition");
                condition.is_some_and(|condition| (side("consequence") && tests_hold(context, condition, key, true)) || (side("alternative") && tests_hold(context, condition, key, false)))
            }
            "if_statement" | "while_statement" | "for_statement" => {
                let condition = holder.child_by_field_name("condition");
                condition.is_some_and(|condition| {
                    (side("consequence") || side("body")) && tests_hold(context, condition, key, true) || side("alternative") && tests_hold(context, condition, key, false)
                })
            }
            "block" | "constructor_body" | "switch_block_statement_group" | "program" => {
                let mut known = false;
                for part in children(holder).into_iter().take_while(|part| part.id() != inner.id()) {
                    if assigns(context, part, key) {
                        known = assigns_fresh(context, part, key);
                    } else if checks_after(context, part, key) || derefs(context, part, key) {
                        known = true;
                    }
                }
                known
            }
            _ => false,
        };
        if proven {
            return true;
        }
        if matches!(holder.kind(), "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body") {
            break;
        }
        inner = holder;
    }
    false
}
