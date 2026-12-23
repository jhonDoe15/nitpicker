//! What becomes of the value of an expression: nothing holds it, the code keeps it where it may be waited for,
//! or it is handed on.
use crate::typescript::rules::effects::callees::declarations::resolved_symbol;
use crate::typescript::rules::effects::flow::{PROMISE_STEPS, is_function_like};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;

const WRAPPERS: [u32; 5] = [
    k::PARENTHESIZED_EXPRESSION,
    k::AS_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::SATISFIES_EXPRESSION,
    k::TYPE_ASSERTION_EXPRESSION,
];

pub enum Fate {
    Dropped,
    /// Stored under this local name, which may never be read.
    Stored(At),
    /// Stored in a property.
    Kept,
    /// Awaited, returned, passed on or read.
    Handed,
}

fn is_side(parent: &At, name: &str, node: &At) -> bool {
    parent.child(name).is_some_and(|side| side.same(node))
}

/// The call a `.then`, `.catch` or `.finally` call steps from.
pub fn stepped_from(call: &At) -> Option<At> {
    let access = call
        .child("expression")
        .filter(|access| access.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let step = access.child("name")?.text()?;
    PROMISE_STEPS
        .contains(&step.as_str())
        .then(|| access.child("expression"))
        .flatten()
}

/// Whether a further chain step is called on this value, so the outer call answers for it.
pub fn is_stepped(node: &At) -> bool {
    let mut current = node.clone();
    while let Some(parent) = current.parent().filter(|parent| WRAPPERS.contains(&parent.kind())) {
        current = parent;
    }
    let Some(access) = current
        .parent()
        .filter(|parent| parent.is(k::PROPERTY_ACCESS_EXPRESSION))
    else {
        return false;
    };
    let step = access.child("name").and_then(|name| name.text()).unwrap_or_default();
    PROMISE_STEPS.contains(&step.as_str())
        && is_side(&access, "expression", &current)
        && access
            .parent()
            .is_some_and(|call| call.is(k::CALL_EXPRESSION) && is_side(&call, "expression", &access))
}

fn is_read(types: &mut Types, name: &At) -> bool {
    let Some(scope) = name.chain().find(|node| is_function_like(node.kind())) else {
        return true;
    };
    let (Some(text), Some(symbol)) = (name.text(), resolved_symbol(types, name)) else {
        return true;
    };
    let mut pending = vec![scope];
    while let Some(node) = pending.pop() {
        let voided = node.parent().is_some_and(|parent| parent.is(k::VOID_EXPRESSION));
        let other =
            node.is(k::IDENTIFIER) && !node.same(name) && !voided && node.text().as_deref() == Some(text.as_str());
        if other && resolved_symbol(types, &node) == Some(symbol) {
            return true;
        }
        if node.is(k::SHORTHAND_PROPERTY_ASSIGNMENT)
            && node.child("name").and_then(|name| name.text()) == Some(text.clone())
        {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

pub fn is_dropped(types: &mut Types, expression: &At) -> bool {
    match fate(expression) {
        Fate::Dropped => true,
        Fate::Stored(name) => !is_read(types, &name),
        Fate::Kept | Fate::Handed => false,
    }
}

pub fn fate(expression: &At) -> Fate {
    let mut node = expression.clone();
    while let Some(parent) = node.parent() {
        match parent.kind() {
            kind if WRAPPERS.contains(&kind) => {}
            k::VOID_EXPRESSION | k::EXPRESSION_STATEMENT => return Fate::Dropped,
            k::CONDITIONAL_EXPRESSION
                if is_side(&parent, "whenTrue", &node) || is_side(&parent, "whenFalse", &node) => {}
            k::BINARY_EXPRESSION => {
                let operator = parent
                    .child("operatorToken")
                    .map(|token| token.kind())
                    .unwrap_or_default();
                let right = is_side(&parent, "right", &node);
                match operator {
                    k::COMMA_TOKEN if !right => return Fate::Dropped,
                    k::COMMA_TOKEN | k::AMPERSAND_AMPERSAND_TOKEN | k::BAR_BAR_TOKEN | k::QUESTION_QUESTION_TOKEN
                        if right => {}
                    k::EQUALS_TOKEN if right => {
                        let property = parent.child("left").is_some_and(|left| {
                            matches!(
                                left.kind(),
                                k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION
                            )
                        });
                        return if property { Fate::Kept } else { Fate::Handed };
                    }
                    _ => return Fate::Handed,
                }
            }
            k::VARIABLE_DECLARATION => {
                let name = parent
                    .child("name")
                    .filter(|name| name.is(k::IDENTIFIER) && is_side(&parent, "initializer", &node));
                return match name {
                    Some(name) => Fate::Stored(name),
                    None => Fate::Handed,
                };
            }
            _ => return Fate::Handed,
        }
        node = parent;
    }
    Fate::Handed
}
