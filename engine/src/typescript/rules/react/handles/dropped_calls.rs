//! `dropped-handles.mts`: the calls in an effect body whose result is dropped or kept in a local never used.
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::react::{own_nodes, references_of};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

const ROOT_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "ChainExpression",
    "AwaitExpression",
];

pub struct HandleCall<'s> {
    pub call: Node<'s>,
    pub kept: Option<Node<'s>>,
}

fn call_of(node: Option<Node>) -> Option<Node> {
    let inner = node.map(|node| {
        if node.is("ChainExpression") {
            node.node("expression")
        } else {
            Some(node)
        }
    })?;
    inner.filter(|inner| inner.is("CallExpression"))
}

fn dropped_call<'s>(node: Node<'s>) -> Option<HandleCall<'s>> {
    if !node.is("ExpressionStatement") {
        return None;
    }
    call_of(node.node("expression")).map(|call| HandleCall { call, kept: None })
}

/// `reference.init`: the write of a declarator that has an initializer.
fn is_init(scopes: &Scopes, symbol: oxc_semantic::SymbolId, reference: &Reference) -> bool {
    scopes.defs(symbol).iter().any(|definition| {
        let initialized = definition.node.get("init") != Value::Null;
        definition.kind == DefKind::Variable && definition.name == reference.identifier && initialized
    })
}

fn unused_local<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<HandleCall<'s>> {
    let id = node
        .node("id")
        .filter(|id| node.is("VariableDeclarator") && id.is("Identifier"))?;
    let call = call_of(node.node("init"))?;
    let used = declared_variables(scopes, node).into_iter().any(|symbol| {
        references_of(scopes, symbol)
            .iter()
            .any(|reference| !is_init(scopes, symbol, reference))
    });
    (!used).then_some(HandleCall { call, kept: Some(id) })
}

fn returns_cleanup(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .any(|node| node.is("ReturnStatement") && node.node("argument").is_some())
}

fn unwrapped(mut node: Node) -> Node {
    while ROOT_WRAPPERS.contains(&node.kind()) {
        let inner = if node.is("AwaitExpression") {
            node.node("argument")
        } else {
            node.node("expression")
        };
        let Some(inner) = inner else { break };
        node = inner;
    }
    node
}

fn root_node(call: Node) -> Option<Node> {
    let mut current = unwrapped(call);
    loop {
        if current.is("CallExpression") {
            current = unwrapped(current.node("callee")?);
        } else if current.is("MemberExpression") {
            current = unwrapped(current.node("object")?);
        } else {
            return Some(current);
        }
    }
}

fn local_receiver(scopes: &Scopes, call: Node, body: Node) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let Some(root) = callee.and_then(root_node).filter(|root| root.is("Identifier")) else {
        return false;
    };
    let Some(definition) = defs(scopes, root).into_iter().next() else {
        return false;
    };
    definition.node.start() >= body.start() && definition.node.end() <= body.end()
}

/// `unreleasedCalls`: none when the effect returns something, else its dropped calls and unused locals.
pub fn unreleased_calls<'s>(scopes: &Scopes<'_, 's>, body: Node<'s>) -> Vec<HandleCall<'s>> {
    let nodes = own_nodes(body);
    if returns_cleanup(&nodes) {
        return Vec::new();
    }
    nodes
        .into_iter()
        .filter_map(|node| dropped_call(node).or_else(|| unused_local(scopes, node)))
        .filter(|found| !local_receiver(scopes, found.call, body))
        .collect()
}
