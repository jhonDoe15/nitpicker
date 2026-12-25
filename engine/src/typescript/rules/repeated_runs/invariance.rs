//! `loop-invariance.mts` and `plain-paths.mts`: the loop or callback a node repeats in, and whether a value stays the
//! same on every pass of it.
use super::{Role, callback_role, is_function, member_chain, runs_on_one_value, some_node};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const VARYING: &[&str] = &[
    "AssignmentExpression",
    "AwaitExpression",
    "CallExpression",
    "ImportExpression",
    "NewExpression",
    "TaggedTemplateExpression",
    "UpdateExpression",
    "YieldExpression",
];
const LOOPS: &[&str] = &[
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepeatKind {
    Loop,
    Callback,
}

#[derive(Clone, Copy)]
pub struct Repeat<'v> {
    pub node: Node<'v>,
    pub kind: RepeatKind,
}

/// `innermostRepeat`: the loop whose body holds the node, or the iteration callback, whichever is closer; nothing
/// when another function comes first.
pub fn innermost_repeat(node: Node) -> Option<Repeat> {
    let mut child = node;
    for ancestor in node.ancestors() {
        if LOOPS.contains(&ancestor.kind()) && ancestor.node("body") == Some(child) {
            return Some(Repeat {
                node: ancestor,
                kind: RepeatKind::Loop,
            });
        }
        if is_function(ancestor) && !runs_on_one_value(ancestor) {
            return (callback_role(ancestor) == Some(Role::Callback)).then_some(Repeat {
                node: ancestor,
                kind: RepeatKind::Callback,
            });
        }
        child = ancestor;
    }
    None
}

fn runs_over_literal(repeat: Repeat) -> bool {
    if repeat.node.is("ForOfStatement") {
        return repeat
            .node
            .node("right")
            .is_some_and(|right| right.is("ArrayExpression"));
    }
    let call = if repeat.kind == RepeatKind::Callback {
        repeat.node.parent()
    } else {
        None
    };
    call.filter(|call| call.is("CallExpression"))
        .and_then(|call| call.node("callee"))
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"))
        .is_some_and(|object| object.is("ArrayExpression"))
}

/// `openRepeat`: the innermost repeat, unless it runs over a literal list.
pub fn open_repeat(node: Node) -> Option<Repeat> {
    innermost_repeat(node).filter(|repeat| !runs_over_literal(*repeat))
}

fn declared_inside(scopes: &Scopes, symbol: SymbolId, boundary: Node) -> bool {
    scopes
        .defs(symbol)
        .iter()
        .any(|definition| boundary.contains(definition.name))
}

/// `writtenInside`: a write other than the initializer, within the boundary.
fn written_inside(scopes: &Scopes, symbol: SymbolId, boundary: Node) -> bool {
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    scopes.references(symbol).iter().any(|reference| {
        reference.write && !names.contains(&reference.identifier) && boundary.contains(reference.identifier)
    })
}

fn member_written_inside(name: &str, boundary: Node) -> bool {
    some_node(boundary, &mut |node| {
        let target = match node.kind() {
            "AssignmentExpression" => node.node("left"),
            "UpdateExpression" => node.node("argument"),
            _ => return false,
        };
        let Some(target) = target else { return false };
        let chain = member_chain(target);
        let root = chain[chain.len() - 1];
        chain.len() > 1 && root.is("Identifier") && root.name().as_deref() == Some(name)
    })
}

const SIGNATURES: &[&str] = &[
    "TSFunctionType",
    "TSConstructorType",
    "TSMethodSignature",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
];

/// A name the ESLint scope manager declares in a type and oxc does not: a parameter of a function type or a
/// signature, or the key of a mapped type.
fn is_type_binding(identifier: Node) -> bool {
    let mut current = identifier;
    while let Some(parent) = current.parent() {
        let pattern = match parent.kind() {
            "RestElement" => parent.node("argument") == Some(current),
            "AssignmentPattern" => parent.node("left") == Some(current),
            "ArrayPattern" | "ObjectPattern" => true,
            "Property" => {
                parent.node("value") == Some(current)
                    && parent.parent().is_some_and(|object| object.is("ObjectPattern"))
            }
            _ => false,
        };
        if pattern {
            current = parent;
            continue;
        }
        let mapped = |node: Node| {
            node.is("TSMappedType")
                && (node.node("key") == Some(current) || node.node("typeParameter") == Some(current))
        };
        return (SIGNATURES.contains(&parent.kind()) && parent.nodes("params").contains(&current))
            || (current == identifier && mapped(parent))
            || (current == identifier
                && parent.is("TSTypeParameter")
                && parent.node("name") == Some(identifier)
                && parent.parent().is_some_and(mapped_parent));
    }
    false
}

fn mapped_parent(node: Node) -> bool {
    node.is("TSMappedType")
}

fn invariant_name(scopes: &Scopes, identifier: Node, boundary: Node) -> bool {
    if is_type_binding(identifier) {
        return false;
    }
    let name = identifier.name().unwrap_or_default();
    let Some(symbol) = variable_of(scopes, identifier).filter(|symbol| !scopes.defs(*symbol).is_empty()) else {
        return name != "arguments";
    };
    !(declared_inside(scopes, symbol, boundary)
        || written_inside(scopes, symbol, boundary)
        || member_written_inside(&name, boundary))
}

/// `invariantIn`: no call, write, function or name that changes within the boundary.
pub fn invariant_in(scopes: &Scopes, expression: Node, boundary: Node) -> bool {
    !some_node(expression, &mut |node| {
        VARYING.contains(&node.kind())
            || is_function(node)
            || (node.is("Identifier") && !invariant_name(scopes, node, boundary))
    })
}

/// `isPlainPath`: a name, or plain member reads on a name or on `this`.
pub fn is_plain_path(node: Node) -> bool {
    let chain = member_chain(node);
    let (root, steps) = chain.split_last().expect("chain");
    steps
        .iter()
        .all(|step| step.is("MemberExpression") && !step.flag("computed"))
        && (root.is("Identifier") || (!steps.is_empty() && root.is("ThisExpression")))
}
