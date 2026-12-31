//! UC_USELESS_VOID_METHOD: a `void` method that only makes and changes objects nobody sees (`useless.rs`) and works on
//! its own locals, with the conditions, loops and `try` statements around that, on the line of the closing brace.
//! The priority is 1 when the method has more than 40 bytes of code, 3 (not reported) when it has fewer than 16, and
//! 2 between. SpotBugs also reports methods without any such object, and those that make an object of a class of the
//! run whose constructor has no side effect; those are not reported here.
use super::super::Context;
use super::super::catches;
use super::useless::{Useless, made_of_tracked, mutates};
use crate::engine::source::{children, named_children, walk};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The first useless object of the method and the priority of the finding.
pub(super) fn only_useless<'a>(
    context: &Context<'a>,
    member: Node<'a>,
    body: Node<'a>,
    useless: &[Useless<'a>],
) -> Option<(Node<'a>, u8)> {
    let void = member
        .child_by_field_name("type")
        .is_some_and(|written| written.kind() == "void_type");
    let first = useless.first()?.value;
    if member.kind() != "method_declaration" || !void || !plain(context, body, useless) {
        return None;
    }
    match catches::method_bytes(context, body) {
        0..16 => None,
        16..=40 => Some((first, 2)),
        _ => Some((first, 1)),
    }
}

/// Whether javac joins an expression at compile time: literals and constants.
fn constant(context: &Context, node: Node) -> bool {
    match node.kind() {
        "parenthesized_expression" | "binary_expression" => {
            named_children(node).into_iter().all(|part| constant(context, part))
        }
        "identifier" | "field_access" => context.resolver.constant_field(node),
        kind => kind.ends_with("literal") && kind != "null_literal",
    }
}

/// Whether an expression has no effect SpotBugs sees: no calls, stores or lambdas, no text joined at run time, and
/// no objects but `Object` and those of followed classes.
fn inert(context: &Context, node: Node) -> bool {
    let mut inert = true;
    walk(node, |part| {
        inert &= match part.kind() {
            "method_invocation"
            | "assignment_expression"
            | "update_expression"
            | "lambda_expression"
            | "method_reference"
            | "switch_expression" => false,
            "object_creation_expression" => {
                made_of_tracked(context, part)
                    || matches!(context.resolver.type_of(part), Some(Type::Class(name, _)) if name == "java.lang.Object")
                        && children(part).iter().all(|inner| inner.kind() != "class_body")
            }
            "binary_expression" => {
                constant(context, part)
                    || context
                        .resolver
                        .type_of(part)
                        .is_none_or(|kind| kind.name() != "java.lang.String")
            }
            _ => true,
        };
    });
    inert
}

/// Whether a statement only makes followed objects, changes them or works on locals, with the conditions, loops and
/// `try` statements around such statements.
fn plain<'a>(context: &Context<'a>, statement: Node<'a>, useless: &[Useless<'a>]) -> bool {
    let within = |parts: Vec<Node<'a>>| {
        parts
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .all(|part| plain(context, part, useless))
    };
    let field = |name: &str| statement.child_by_field_name(name);
    let harmless = |name: &str| field(name).is_none_or(|part| inert(context, part));
    match statement.kind() {
        "local_variable_declaration" => crate::java::helpers::declarators(statement)
            .into_iter()
            .filter_map(|declarator| declarator.child_by_field_name("value"))
            .all(|value| useless.iter().any(|found| found.value.id() == value.id()) || inert(context, value)),
        "expression_statement" => {
            let inner = named_children(statement)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            inner.is_some_and(|inner| changes(context, inner, useless))
        }
        "break_statement" | "continue_statement" => true,
        "return_statement"
        | "block"
        | "finally_clause"
        | "labeled_statement"
        | "switch_block"
        | "switch_block_statement_group" => within(named_children(statement)),
        "identifier" | "switch_label" => true,
        "catch_clause" => within(field("body").into_iter().collect()),
        "try_statement" => within(named_children(statement)),
        "if_statement" => {
            harmless("condition") && within(field("consequence").into_iter().chain(field("alternative")).collect())
        }
        "while_statement" | "do_statement" => harmless("condition") && within(field("body").into_iter().collect()),
        "enhanced_for_statement" => harmless("value") && within(field("body").into_iter().collect()),
        "switch_expression" | "switch_statement" => {
            harmless("condition") && within(field("body").into_iter().collect())
        }
        "synchronized_statement" => {
            let lock = statement.named_child(0);
            lock.is_none_or(|lock| inert(context, lock)) && within(field("body").into_iter().collect())
        }
        "for_statement" => {
            let parts = |name: &str| -> Vec<Node<'a>> {
                statement.children_by_field_name(name, &mut statement.walk()).collect()
            };
            let steps = |part: Node<'a>| match part.kind() {
                "local_variable_declaration" => plain(context, part, useless),
                _ => changes(context, part, useless),
            };
            harmless("condition")
                && parts("init").into_iter().chain(parts("update")).all(steps)
                && within(field("body").into_iter().collect())
        }
        _ => false,
    }
}

/// Whether an expression used as a statement changes only a followed object or a local.
fn changes<'a>(context: &Context<'a>, inner: Node<'a>, useless: &[Useless<'a>]) -> bool {
    let local = |target: Option<Node>| {
        target.map(unwrap).is_some_and(|target| {
            target.kind() == "identifier"
                && matches!(
                    context.resolver.binding(target, context.text(target)),
                    Some(Binding::Local(_))
                )
        })
    };
    let found = useless
        .iter()
        .find(|found| found.uses.iter().any(|used| used.id() == inner.id()));
    let harmless = |name: &str| inner.child_by_field_name(name).is_none_or(|part| inert(context, part));
    match (inner.kind(), found) {
        ("method_invocation", Some(_)) => {
            let clears = inner
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "clear");
            (clears || mutates(context, inner)) && harmless("arguments")
        }
        ("assignment_expression", Some(found)) => found.array && harmless("left") && harmless("right"),
        ("assignment_expression", None) => local(inner.child_by_field_name("left")) && harmless("right"),
        ("update_expression", _) => local(inner.named_child(0)),
        _ => false,
    }
}
