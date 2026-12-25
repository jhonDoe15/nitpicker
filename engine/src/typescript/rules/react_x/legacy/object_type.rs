//! `resolveObjectType` of `@eslint-react/var`: the construction an expression evaluates to, followed through the
//! variables of the scope it is read in.
use super::super::render::defs_of;
use super::super::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::static_value::calls::mark_unsure;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::value_checks::bounds::guard::scope_block;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Function,
    Other,
}

pub struct Construction<'v> {
    pub kind: Kind,
    pub node: Node<'v>,
}

const PLAIN: [&str; 6] = [
    "JSXElement",
    "JSXFragment",
    "ArrayExpression",
    "ObjectExpression",
    "ClassExpression",
    "NewExpression",
];
/// Past this many steps the JS original is in a cycle of names it never leaves, and fails.
const MAX_DEPTH: usize = 512;
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

fn found(kind: Kind, node: Node) -> Option<Construction> {
    Some(Construction { kind, node })
}

/// `resolve(context, node, { at: -1, localOnly: true })` after the parameter check: the last definition of the
/// name in the scope it is read in.
fn local_value<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let name = identifier.name()?;
    let here = scope_block(identifier);
    if in_field_initializer(identifier, here) {
        return None;
    }
    if here.is("TSEnumDeclaration") {
        return enum_member(here, &name);
    }
    let symbol = scopes.variable_by_name(&name, identifier.start())?;
    let (_, block) = scopes.scope_of(symbol)?;
    if block != here {
        return None;
    }
    let definitions = defs_of(scopes, symbol);
    if here.is("CatchClause")
        && definitions
            .iter()
            .any(|definition| definition.kind == DefKind::CatchClause)
        && in_catch_body(identifier, here)
    {
        return None;
    }
    let definition = definitions.into_iter().last()?;
    match definition.kind {
        DefKind::Parameter => None,
        DefKind::FunctionName | DefKind::ClassName => Some(definition.node),
        DefKind::Variable if definition.node.node("id") == Some(definition.name) => definition
            .node
            .node("init")
            .filter(|init| !init.is("VariableDeclaration")),
        DefKind::Other if definition.node.is("TSEnumDeclaration") => Some(definition.node),
        DefKind::Other if definition.node.is("TSEnumMember") => definition.node.node("initializer"),
        _ => None,
    }
}

/// A name read in a class field's initializer, outside any function there: ESLint gives the initializer a scope of
/// its own, with no variables.
fn in_field_initializer(identifier: Node, here: Node) -> bool {
    let mut child = identifier;
    for ancestor in identifier.ancestors() {
        if ancestor == here {
            return false;
        }
        if (ancestor.is("PropertyDefinition") || ancestor.is("AccessorProperty"))
            && ancestor.node("value") == Some(child)
        {
            return true;
        }
        child = ancestor;
    }
    false
}

/// A name read in a catch clause's body: ESLint scopes the body as a block of its own, apart from the parameter.
fn in_catch_body(identifier: Node, clause: Node) -> bool {
    clause.node("body").is_some_and(|body| body.contains(identifier))
}

/// An enum member's initializer, by the name the enum's scope declares it under.
fn enum_member<'v>(declaration: Node<'v>, name: &str) -> Option<Node<'v>> {
    let members = declaration
        .node("body")
        .map(|body| body.nodes("members"))
        .unwrap_or_else(|| declaration.nodes("members"));
    let member = members.into_iter().rev().find(|member| {
        member
            .node("id")
            .is_some_and(|id| id.is("Identifier") && id.name().as_deref() == Some(name))
    })?;
    member.node("initializer")
}

fn is_identifier(node: Node, name: &str) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some(name)
}

/// A call constructs something unknown, unless it converts to a primitive.
fn call<'v>(node: Node<'v>) -> Option<Construction<'v>> {
    let callee = unwrap(node.node("callee")?);
    if ["Boolean", "String", "Number"]
        .iter()
        .any(|name| is_identifier(callee, name))
    {
        return None;
    }
    found(Kind::Other, node)
}

fn is_regex(node: Node) -> bool {
    matches!(node.get("regex"), Value::Node(_))
}

/// `resolveObjectType(context, node)`.
pub fn object_type<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>, depth: usize) -> Option<Construction<'v>> {
    let node = node?;
    if depth > MAX_DEPTH {
        mark_unsure();
        return None;
    }
    let next = |inner: Option<Node<'v>>| object_type(scopes, inner, depth + 1);
    match node.kind() {
        kind if PLAIN.contains(&kind) || kind == "ThisExpression" => found(Kind::Other, node),
        kind if FUNCTIONS.contains(&kind) => found(Kind::Function, node),
        "Literal" => is_regex(node).then_some(Construction {
            kind: Kind::Other,
            node,
        }),
        "Identifier" => next(local_value(scopes, node)),
        "MemberExpression" => next(node.node("object")),
        "AssignmentExpression" | "AssignmentPattern" => next(node.node("right")),
        "LogicalExpression" => next(node.node("left")).or_else(|| next(node.node("right"))),
        "ConditionalExpression" => next(node.node("consequent")).or_else(|| next(node.node("alternate"))),
        "SequenceExpression" => next(node.nodes("expressions").last().copied()),
        "CallExpression" => call(node),
        _ => next(node.node("expression")),
    }
}

/// `getHumanReadableKind`: `regexp literal`, else the node type in lower case words.
pub fn readable_kind(node: Node) -> String {
    if node.is("Literal") {
        return match node.get("value") {
            _ if is_regex(node) => "regexp literal".into(),
            Value::Text(..) => "string literal".into(),
            Value::Number(_) => "number literal".into(),
            Value::Bool(_) => "boolean literal".into(),
            _ if node.has("bigint") => "bigint literal".into(),
            _ => "null literal".into(),
        };
    }
    let kind: Vec<char> = node.kind().chars().collect();
    let mut words = String::new();
    for (at, unit) in kind.iter().enumerate() {
        let lower_before = at > 0 && kind[at - 1].is_ascii_lowercase();
        let upper_run = at > 0
            && kind[at - 1].is_ascii_uppercase()
            && kind.get(at + 1).is_some_and(|next| next.is_ascii_lowercase());
        if unit.is_ascii_uppercase() && (lower_before || upper_run) {
            words.push(' ');
        }
        words.push(unit.to_ascii_lowercase());
    }
    words
}
