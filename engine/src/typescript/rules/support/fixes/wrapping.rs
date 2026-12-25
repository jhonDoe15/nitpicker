//! `getWrappingFixer` of typescript-eslint: a node's text replaced by an expression built around another node's
//! text, with the parentheses the new precedence needs and a semicolon where the statement before would run on.
use super::Edit;
use super::edits::text_of;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::{char_before, token_after};

const STRONG: &[&str] = &[
    "Literal",
    "Identifier",
    "TSTypeReference",
    "TSTypeOperator",
    "ArrayExpression",
    "ObjectExpression",
    "MemberExpression",
    "CallExpression",
    "NewExpression",
    "TaggedTemplateExpression",
    "TSInstantiationExpression",
];
const WEAK_PARENTS: &[&str] = &[
    "UpdateExpression",
    "UnaryExpression",
    "BinaryExpression",
    "LogicalExpression",
    "ConditionalExpression",
    "AwaitExpression",
];
const LEFT_OPERAND_PARENTS: &[&str] = &["BinaryExpression", "LogicalExpression", "AssignmentExpression"];
const NEEDS_SEMICOLON: &[char] = &['`', '(', '['];

fn holds(parent: Node, key: &str, node: Node) -> bool {
    parent.node(key) == Some(node)
}

/// `isStrongPrecedenceNode`.
fn is_strong(node: Node) -> bool {
    STRONG.contains(&node.kind())
}

/// `isWeakPrecedenceParent`.
fn is_weak_parent(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if WEAK_PARENTS.contains(&parent.kind()) {
        return true;
    }
    let calls = parent.is("CallExpression") || parent.is("NewExpression");
    (parent.is("MemberExpression") && holds(parent, "object", node))
        || (calls && holds(parent, "callee", node))
        || (parent.is("TaggedTemplateExpression") && holds(parent, "tag", node))
}

/// `isParenthesized` for a node whose parent puts no parentheses of its own around it (a weak parent, an arrow's
/// parameter list): a `(` before and a `)` after are the node's.
pub fn is_parenthesized(context: &Context, node: Node) -> bool {
    let after = token_after(context, node.end()).and_then(|at| context.file.text[at as usize..].chars().next());
    char_before(context, node.start()) == Some('(') && after == Some(')')
}

/// `isLeftHandSide`.
fn is_left_hand_side(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    parent.is("UpdateExpression")
        || (LEFT_OPERAND_PARENTS.contains(&parent.kind()) && holds(parent, "left", node))
        || (parent.is("ConditionalExpression") && holds(parent, "test", node))
        || (parent.is("CallExpression") && holds(parent, "callee", node))
        || (parent.is("TaggedTemplateExpression") && holds(parent, "tag", node))
}

/// The last character of the statement before `statement` in its block, when there is one.
fn previous_statement_end(context: &Context, statement: Node) -> Option<char> {
    let block = statement
        .parent()
        .filter(|block| block.is("Program") || block.is("BlockStatement"))?;
    let body = block.nodes("body");
    let index = body.iter().position(|item| *item == statement)?;
    let previous = body.get(index.checked_sub(1)?)?;
    context.file.text[..previous.end() as usize].chars().next_back()
}

/// `isMissingSemicolonBefore`.
fn is_missing_semicolon_before(context: &Context, node: Node) -> bool {
    let mut node = node;
    loop {
        let Some(parent) = node.parent() else { return false };
        if parent.is("ExpressionStatement") && previous_statement_end(context, parent).is_some_and(|last| last != ';') {
            return true;
        }
        if !is_left_hand_side(node) {
            return false;
        }
        node = parent;
    }
}

fn is_object_in_one_line_return(node: Node, inner: Node) -> bool {
    let returned = node
        .parent()
        .is_some_and(|parent| parent.is("ArrowFunctionExpression") && holds(parent, "body", node));
    returned && inner.is("ObjectExpression")
}

/// The edit `getWrappingFixer({ node, innerNode: inner, wrap })` makes.
pub fn wrapping(context: &Context, node: Node, inner: Node, wrap: impl Fn(&str) -> String) -> Edit {
    let mut code = text_of(context, inner).to_string();
    if !is_strong(inner) || is_object_in_one_line_return(node, inner) {
        code = format!("({code})");
    }
    let mut code = wrap(&code);
    if is_weak_parent(node) && !is_parenthesized(context, node) {
        code = format!("({code})");
    }
    if code.starts_with(NEEDS_SEMICOLON) && is_missing_semicolon_before(context, node) {
        code = format!(";{code}");
    }
    Edit::replace(node.start(), node.end(), code)
}
