//! FindDoubleCheck rebuilt from what SpotBugs 4.3.x-4.9.x reports on test code (measured on 4.9.3). It looks at
//! the first `synchronized` block of a method only: SpotBugs stops looking once it has seen any monitor.
//! - The block must be guarded by a check of one field made just before it: `f == null` around it, `!= null`
//!   when the block is the `else` branch or follows an `if` that returns a plain value, or a `boolean` field
//!   (`if (!ready)`, `if (ready) return;`). The check may read a local copied from the field on the line before.
//!   A `!= null` check with anything but a plain `return` in the other branch is not taken, nor is a `boolean`
//!   check around a block too small to be jumped over (the engine estimates the size of the bytecode; measured:
//!   a block of two statements on a static flag is silent, three or more fire).
//! - The first statement of the block, or the one after a copy of the field into a local, must check the same field.
//! - The first `f = ...` that follows the inner check, inside the block or not, is the store. A field that is
//!   not `volatile` and not a `String` is DC_DOUBLECHECK, at priority 2, on the line of the outer check, one per
//!   method. The place is the field.
//! - A `volatile` field of a reference type or an array is checked further: the first change made through the
//!   field itself before the next `synchronized` block, a call of a method that may change fields
//!   (`values/conditions/calls.rs`), a store into a field of the object or into the array, is
//!   DC_PARTIALLY_CONSTRUCTED, priority 2, on the line of that change. Reads, calls on a copy in a local and a
//!   `volatile` flag or `String` report nothing.
use super::super::idioms::Compiled;
use super::super::taint::lines;
use super::super::values::conditions::calls::changes;
use super::super::{Context, fields, names};
use super::in_order;
use crate::engine::source::{named_children, parent, walk};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

pub const DOUBLE: &str = "DC_DOUBLECHECK";
pub const PARTIAL: &str = "DC_PARTIALLY_CONSTRUCTED";

/// The declaring class and name of a field.
type Key = (String, String);

/// What a condition tests: a field against `null` (`true` for `== null`), or a `boolean` field.
#[derive(Clone, Copy, PartialEq)]
enum Test {
    Null(bool),
    Flag,
}

/// A block this long (as the estimate of its bytecode) is jumped over by a `boolean` check.
const FAR: usize = 34;

fn code(node: Node) -> bool {
    !node.kind().ends_with("comment")
}

fn statements(node: Node) -> Vec<Node> {
    if node.kind() == "block" {
        named_children(node).into_iter().filter(|part| code(*part)).collect()
    } else {
        vec![node]
    }
}

/// The field a name stands for, or the field a local was just copied from by the statement before `at`.
fn read(context: &Context, operand: Node, at: Node) -> Option<Key> {
    let operand = unwrap(operand);
    if let Some(key) = fields::field_key(context, operand) {
        return Some(key);
    }
    if operand.kind() != "identifier"
        || !matches!(
            context.resolver.binding(operand, context.text(operand)),
            Some(Binding::Local(_))
        )
    {
        return None;
    }
    let name = context.text(operand);
    let before =
        std::iter::successors(at.prev_named_sibling(), |node| node.prev_named_sibling()).find(|node| code(*node))?;
    let value = match before.kind() {
        "local_variable_declaration" => named_children(before)
            .into_iter()
            .find(|part| {
                part.kind() == "variable_declarator"
                    && part
                        .child_by_field_name("name")
                        .is_some_and(|id| context.text(id) == name)
            })?
            .child_by_field_name("value")?,
        "expression_statement" => {
            let assign = named_children(before)
                .into_iter()
                .find(|part| part.kind() == "assignment_expression")?;
            assign
                .child_by_field_name("left")
                .filter(|left| context.text(*left) == name)?;
            assign.child_by_field_name("right")?
        }
        _ => return None,
    };
    fields::field_key(context, unwrap(value))
}

fn field_type<'c>(context: &'c Context, key: &Key) -> Option<(Type, u32)> {
    context
        .resolver
        .index
        .field(&key.0, &key.1)
        .map(|(_, field)| (field.kind.clone(), field.flags))
}

/// The field and the test of the condition of an `if`.
fn tested(context: &Context, branch: Node) -> Option<(Key, Test)> {
    let condition = unwrap(branch.child_by_field_name("condition")?);
    let (operand, test) = match condition.kind() {
        "binary_expression" => {
            let operator = context.text(condition.child_by_field_name("operator")?);
            let (left, right) = (
                condition.child_by_field_name("left")?,
                condition.child_by_field_name("right")?,
            );
            let operand = if right.kind() == "null_literal" {
                left
            } else if left.kind() == "null_literal" {
                right
            } else {
                return None;
            };
            if !matches!(operator, "==" | "!=") {
                return None;
            }
            (operand, Test::Null(operator == "=="))
        }
        "unary_expression" if context.text(condition.child_by_field_name("operator")?) == "!" => {
            (condition.child_by_field_name("operand")?, Test::Flag)
        }
        _ => (condition, Test::Flag),
    };
    let key = read(context, operand, branch)?;
    let (kind, _) = field_type(context, &key)?;
    let fits = match test {
        Test::Flag => matches!(kind, Type::Primitive("boolean")),
        Test::Null(_) => !matches!(kind, Type::Primitive(_)),
    };
    fits.then_some((key, test))
}

/// A branch that only returns nothing or a plain value, short enough for the check to jump over.
fn short(branch: Node) -> bool {
    let [only] = statements(branch)[..] else { return false };
    only.kind() == "return_statement"
        && named_children(only)
            .into_iter()
            .filter(|part| code(*part))
            .all(|value| {
                matches!(
                    unwrap(value).kind(),
                    "identifier"
                        | "field_access"
                        | "this"
                        | "null_literal"
                        | "true"
                        | "false"
                        | "decimal_integer_literal"
                )
            })
}

/// A rough size of the bytecode of a branch, as javac writes it for a `synchronized` block.
fn size(context: &Context, branch: Node) -> usize {
    let mut total = 19;
    walk(branch, |node| {
        total += match node.kind() {
            "identifier"
                if parent(node).is_some_and(|up| {
                    up.kind() == "assignment_expression" && up.child_by_field_name("left") == Some(node)
                }) =>
            {
                0
            }
            "identifier" => match context.resolver.binding(node, context.text(node)) {
                Some(Binding::Field(_, _, field)) if field.flags & flag::STATIC != 0 => 3,
                Some(Binding::Field(..)) => 4,
                Some(Binding::Local(_)) => 1,
                _ => 0,
            },
            "true" | "false" | "null_literal" | "decimal_integer_literal" | "string_literal" => 1,
            "assignment_expression" | "if_statement" => 3,
            "update_expression" | "method_invocation" => 4,
            "object_creation_expression" => 5,
            "class_literal" | "binary_expression" => 2,
            "return_statement" => 1,
            _ => 0,
        };
    });
    total
}

/// The `if` whose check guards the block, with the field it tests.
fn outer<'a>(context: &Context, block: Node<'a>) -> Option<(Node<'a>, Key)> {
    let up = parent(block)?;
    // The branch of an `if` the block opens: the block alone, or the `{ }` whose first statement it is.
    let branch = if up.kind() == "block" && statements(up).first() == Some(&block) {
        up
    } else {
        block
    };
    if let Some(check) = parent(branch).filter(|check| check.kind() == "if_statement") {
        let (key, test) = tested(context, check)?;
        let consequence = check.child_by_field_name("consequence")?;
        let kept = if consequence == branch {
            match test {
                Test::Null(equal) => equal,
                Test::Flag => size(context, consequence) >= FAR,
            }
        } else if check.child_by_field_name("alternative") == Some(branch) {
            test != Test::Null(true) && short(consequence)
        } else {
            false
        };
        return kept.then_some((check, key));
    }
    let check =
        std::iter::successors(block.prev_named_sibling(), |node| node.prev_named_sibling()).find(|node| code(*node))?;
    if check.kind() != "if_statement" || check.child_by_field_name("alternative").is_some() {
        return None;
    }
    let (key, test) = tested(context, check)?;
    (test != Test::Null(true) && short(check.child_by_field_name("consequence")?)).then_some((check, key))
}

/// The check at the start of the block, after at most one copy of the field into a local.
fn inner<'a>(context: &Context, block: Node<'a>) -> Option<(Node<'a>, Key)> {
    let body = statements(block.child_by_field_name("body")?);
    let position = usize::from(
        body.first()
            .is_some_and(|first| matches!(first.kind(), "local_variable_declaration" | "expression_statement")),
    );
    let check = body
        .get(position)
        .copied()
        .filter(|check| check.kind() == "if_statement")?;
    let (key, _) = tested(context, check)?;
    Some((check, key))
}

fn stored(context: &Context, node: Node, key: &Key) -> bool {
    node.kind() == "assignment_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "=")
        && node
            .child_by_field_name("left")
            .and_then(|left| fields::field_key(context, unwrap(left)))
            .as_ref()
            == Some(key)
}

/// A change made through the field itself: a call that may change fields, a store into the object or the array.
fn exposing(context: &Context, node: Node, key: &Key) -> bool {
    let through = |holder: Option<Node>| {
        holder
            .and_then(|holder| fields::field_key(context, unwrap(holder)))
            .as_ref()
            == Some(key)
    };
    match node.kind() {
        "method_invocation" => through(node.child_by_field_name("object")) && changes(context, node),
        "assignment_expression" => match node.child_by_field_name("left").map(unwrap) {
            Some(left) if left.kind() == "field_access" => through(left.child_by_field_name("object")),
            Some(left) if left.kind() == "array_access" => through(left.child_by_field_name("array")),
            _ => false,
        },
        _ => false,
    }
}

pub fn check(context: &Context, own: &str, methods: &[Compiled]) {
    if !context.wants(&[DOUBLE, PARTIAL]) {
        return;
    }
    for method in methods {
        let Some(block) = method
            .nodes
            .iter()
            .copied()
            .find(|node| node.kind() == "synchronized_statement")
        else {
            continue;
        };
        let Some((outer_check, key)) = outer(context, block) else {
            continue;
        };
        let Some((inner_check, _)) = inner(context, block).filter(|(_, inner_key)| *inner_key == key) else {
            continue;
        };
        let after = inner_check
            .child_by_field_name("condition")
            .map_or(inner_check.end_byte(), |condition| condition.end_byte());
        let ordered = in_order(&method.nodes);
        let Some(position) = ordered
            .iter()
            .position(|node| node.end_byte() > after && stored(context, *node, &key))
        else {
            continue;
        };
        let Some((kind, flags)) = field_type(context, &key) else {
            continue;
        };
        if matches!(&kind, Type::Class(name, _) if name == "java.lang.String") {
            continue;
        }
        let index = context.resolver.index;
        let owner = if index.is_subtype(own, &key.0) { own } else { &key.0 };
        let qualified = format!("{}.{}", names::binary(context, owner), key.1);
        let place = format!("member:{qualified}@{}", names::field(context, own, owner, &key.1));
        let arguments = vec![qualified.clone(), method.label.clone()];
        if flags & flag::VOLATILE == 0 {
            context.report_listed(
                DOUBLE,
                outer_check,
                context.line(outer_check),
                format!("Possible double-check on {qualified} in {}", method.label),
                place,
                2,
                arguments,
            );
            continue;
        }
        if matches!(kind, Type::Primitive(_)) {
            continue;
        }
        let store = ordered[position];
        let limit = method
            .nodes
            .iter()
            .filter(|node| node.kind() == "synchronized_statement" && node.start_byte() > store.start_byte())
            .map(|node| node.start_byte())
            .min();
        let exposed = ordered[position + 1..]
            .iter()
            .copied()
            .take_while(|node| limit.is_none_or(|limit| node.start_byte() < limit))
            .find(|node| exposing(context, *node, &key));
        if let Some(node) = exposed {
            context.report_listed(
                PARTIAL,
                node,
                lines::line(context, node),
                format!("Possible exposure of partially initialized object in {}", method.label),
                place,
                2,
                arguments,
            );
        }
    }
}
