//! `worklist-loops.mts` and the helpers of `file-calls.mts` it uses: the loops that drain a list they also append to.
use crate::typescript::rules::support::view::Node;

pub struct Worklist<'v> {
    pub loop_node: Node<'v>,
    pub list: String,
    pub pushes: Vec<Node<'v>>,
}

pub struct MethodCall {
    pub receiver: String,
    pub method: String,
}

const APPENDS: [&str; 2] = ["push", "unshift"];
const TAKES: [&str; 2] = ["pop", "shift"];

/// `descendants`: the node and everything under it, parents first, children in key order.
pub fn descendants(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(current) = pending.pop() {
        found.push(current);
        pending.extend(current.children().into_iter().rev());
    }
    found
}

/// `nameOf`.
pub fn name_of(node: Option<Node>) -> Option<String> {
    node.and_then(|node| node.name()).map(|name| name.into_owned())
}

/// `methodCall`.
pub fn method_call(node: Node) -> Option<MethodCall> {
    let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    let object = callee.node("object");
    let receiver = match object {
        Some(object) if object.is("MemberExpression") && object.node("object").is_some_and(|inner| inner.is("ThisExpression")) => name_of(object.node("property")),
        _ => name_of(object),
    };
    Some(MethodCall { receiver: receiver.unwrap_or_default(), method: name_of(callee.node("property")).unwrap_or_else(|| "undefined".to_string()) })
}

fn list_of(node: Node) -> Option<String> {
    if node.is("ForOfStatement") {
        let right = node.node("right")?;
        let on_this = right.is("MemberExpression") && right.node("object").is_some_and(|object| object.is("ThisExpression"));
        return if on_this { name_of(right.node("property")) } else { name_of(Some(right)) };
    }
    descendants(node.node("body")?)
        .into_iter()
        .filter_map(method_call)
        .filter(|call| TAKES.contains(&call.method.as_str()))
        .map(|call| call.receiver)
        .find(|name| !name.is_empty())
}

fn calls_where<'v>(body: Node<'v>, methods: &[&str], on_receiver: &dyn Fn(&str) -> bool) -> Vec<Node<'v>> {
    descendants(body)
        .into_iter()
        .filter(|node| method_call(*node).is_some_and(|call| methods.contains(&call.method.as_str()) && on_receiver(&call.receiver)))
        .collect()
}

/// `worklistOf`.
pub fn worklist_of(node: Node) -> Option<Worklist> {
    let list = list_of(node)?;
    let pushes = calls_where(node.node("body")?, &APPENDS, &|receiver| receiver == list);
    (!pushes.is_empty()).then_some(Worklist { loop_node: node, list, pushes })
}

/// `callsOffList`.
pub fn calls_off_list<'v>(body: Node<'v>, methods: &[&str], list: &str) -> Vec<Node<'v>> {
    calls_where(body, methods, &|receiver| receiver != list)
}

/// The loops `worklistOf` looks at: `ForOfStatement, WhileStatement`.
pub fn is_loop(node: Node) -> bool {
    node.is("ForOfStatement") || node.is("WhileStatement")
}
