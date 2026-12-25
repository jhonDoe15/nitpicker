//! `comparator-outcomes.mts`: the values a sort comparator returns and the branches it chooses between.
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, is_function, unwrap};
use crate::typescript::rules::support::view::{Node, Value};

pub struct Comparator<'v> {
    pub function: Node<'v>,
    pub left: String,
    pub right: String,
}

pub struct Branch<'v> {
    pub test: Node<'v>,
    pub outcome: Option<Node<'v>>,
    pub otherwise: Option<Node<'v>>,
    pub node: Node<'v>,
}

pub fn comparator_of(function: Node<'_>) -> Option<Comparator<'_>> {
    let params = function.list("params");
    let [Some(left), Some(right)] = params.as_slice() else {
        return None;
    };
    if !left.is("Identifier") || !right.is("Identifier") {
        return None;
    }
    Some(Comparator {
        function,
        left: left.name()?.into_owned(),
        right: right.name()?.into_owned(),
    })
}

/// The nodes of the function's body in `depthFirst` order, nested functions as leaves.
pub fn own_nodes(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        found.push(node);
        if !is_function(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}

pub fn returned_values(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    let values: Vec<Node> = own_nodes(function)
        .into_iter()
        .filter(|node| node.is("ReturnStatement"))
        .filter_map(|node| node.node("argument"))
        .collect();
    let last = body.nodes("body").last().copied();
    if last.is_some_and(|last| last.is("ReturnStatement")) {
        values
    } else {
        Vec::new()
    }
}

fn conditional_arms(node: Node) -> Vec<Node> {
    let value = unwrap(node, ASSERTION_FORMS);
    if value.is("ConditionalExpression") {
        value
            .node("consequent")
            .into_iter()
            .chain(value.node("alternate"))
            .collect()
    } else {
        Vec::new()
    }
}

/// The leaves of the tree `arms` gives, in `depthFirst` order.
pub fn leaves<'v>(root: Node<'v>, arms: fn(Node<'v>) -> Vec<Node<'v>>) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(item) = pending.pop() {
        let children = arms(item);
        if children.is_empty() {
            found.push(unwrap(item, ASSERTION_FORMS));
        }
        pending.extend(children.into_iter().rev());
    }
    found
}

pub fn outcomes_of(node: Node) -> Vec<Node> {
    leaves(node, conditional_arms)
}

pub fn number_of(node: Node) -> Option<f64> {
    let mut sign = 1.0;
    let mut item = node;
    loop {
        if item.is("Literal")
            && let Value::Number(value) = item.get("value")
        {
            return Some(sign * value);
        }
        if item.is("UnaryExpression") && item.text("operator").as_deref() == Some("-") {
            sign = -sign;
            item = item.node("argument")?;
        } else {
            return None;
        }
    }
}

pub fn is_non_zero_number(node: Node) -> bool {
    number_of(node).is_some_and(|value| value != 0.0)
}

fn sole_return(node: Node) -> Option<Node> {
    let mut item = node;
    loop {
        if item.is("ReturnStatement") {
            return item.node("argument");
        }
        let body = item.nodes("body");
        if item.is("BlockStatement") && body.len() == 1 {
            item = body[0];
        } else {
            return None;
        }
    }
}

fn value_branch(value: Node) -> Option<Branch> {
    let node = unwrap(value, ASSERTION_FORMS);
    let test = node.node("test").filter(|_| node.is("ConditionalExpression"))?;
    Some(Branch {
        test,
        outcome: node.node("consequent"),
        otherwise: node.node("alternate"),
        node,
    })
}

/// `firstDecision`: the condition both orders reach first, with nothing but declarations before it.
pub fn first_decision(function: Node<'_>) -> Option<Branch<'_>> {
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return value_branch(body);
    }
    let mut statements = body
        .nodes("body")
        .into_iter()
        .filter(|statement| !statement.is("VariableDeclaration"));
    let first = statements.next()?;
    if !first.is("IfStatement") {
        return value_branch(sole_return(first)?);
    }
    let otherwise = first
        .node("alternate")
        .or_else(|| statements.next())
        .and_then(sole_return);
    Some(Branch {
        test: first.node("test")?,
        outcome: first.node("consequent").and_then(sole_return),
        otherwise,
        node: first,
    })
}

pub fn branches_of(function: Node<'_>) -> Vec<Branch<'_>> {
    let mut branches = Vec::new();
    for node in own_nodes(function) {
        let Some(test) = node.node("test") else { continue };
        if node.is("ConditionalExpression") {
            branches.push(Branch {
                test,
                outcome: node.node("consequent"),
                otherwise: node.node("alternate"),
                node,
            });
        } else if node.is("IfStatement") {
            let outcome = node.node("consequent").and_then(sole_return);
            let otherwise = node.node("alternate").and_then(sole_return);
            branches.push(Branch {
                test,
                outcome,
                otherwise,
                node,
            });
        }
    }
    branches
}

fn is_call_of(node: Node, owner: &str, method: &str) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .is_some_and(|callee| {
                callee.node("object").and_then(|object| object.name()).as_deref() == Some(owner)
                    && callee.node("property").and_then(|property| property.name()).as_deref() == Some(method)
            })
}

enum Step<'v> {
    Done(bool),
    Next(Node<'v>),
}

fn unique_step(value: Node<'_>) -> Step<'_> {
    if value.is("NewExpression") {
        return Step::Done(value.node("callee").and_then(|callee| callee.name()).as_deref() == Some("Set"));
    }
    if value.is("ArrayExpression") {
        let elements = value.list("elements");
        return match elements.as_slice() {
            [Some(only)] if only.is("SpreadElement") => only.node("argument").map_or(Step::Done(false), Step::Next),
            _ => Step::Done(false),
        };
    }
    if !value.is("CallExpression") {
        return Step::Done(false);
    }
    if is_call_of(value, "Object", "keys") {
        return Step::Done(true);
    }
    if is_call_of(value, "Array", "from") {
        return value
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .map_or(Step::Done(false), Step::Next);
    }
    let keys = value
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .is_some_and(|callee| callee.node("property").and_then(|property| property.name()).as_deref() == Some("keys"));
    Step::Done(keys && value.list("arguments").is_empty())
}

fn is_unique_source(node: Node) -> bool {
    let mut item = node;
    loop {
        match unique_step(unwrap(item, ASSERTION_FORMS)) {
            Step::Done(done) => return done,
            Step::Next(next) => item = next,
        }
    }
}

pub fn sorts_unique_items(receiver: Node, comparator_text: &str) -> bool {
    let value = unwrap(receiver, ASSERTION_FORMS);
    is_unique_source(value)
        || (is_call_of(value, "Object", "entries")
            && comparator_text.contains("[0]")
            && !comparator_text.contains("[1]"))
}
