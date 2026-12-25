//! The steps of a cleanup block: the release calls and the state resets. Ported from `cleanup-steps.mts`.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::view::Node;

const RELEASE_METHODS: &[&str] = &[
    "close",
    "disconnect",
    "destroy",
    "end",
    "quit",
    "stop",
    "terminate",
    "unsubscribe",
    "dispose",
];
const RESET_VALUES: &[&str] = &["Literal", "NewExpression", "ArrayExpression", "ObjectExpression"];
const NESTING: usize = 4;

/// A statement, or the expression statement `innerStatement` makes of a returned value.
#[derive(Clone, Copy)]
enum Step<'v> {
    Statement(Node<'v>),
    Returned(Node<'v>),
}

/// `releaseCall`: the call when `expression` calls a release method.
pub fn release_call(expression: Node) -> Option<Node> {
    let call = unwrap_expression(expression);
    if !call.is("CallExpression") {
        return None;
    }
    let callee = unwrap_expression(call.node("callee")?);
    let property = name_of(callee.node("property")).unwrap_or_default();
    (callee.is("MemberExpression") && !callee.flag("computed") && RELEASE_METHODS.contains(&property.as_str()))
        .then_some(call)
}

fn single_statement(statement: Option<Node>) -> Option<Node> {
    let statement = statement?;
    let body = statement.nodes("body");
    if statement.is("BlockStatement") && body.len() == 1 {
        Some(body[0])
    } else {
        Some(statement)
    }
}

fn inner_statement(step: Step) -> Option<Step> {
    let Step::Statement(statement) = step else { return None };
    match statement.kind() {
        "IfStatement" if statement.node("alternate").is_none() => {
            single_statement(statement.node("consequent")).map(Step::Statement)
        }
        "ForOfStatement" | "ForInStatement" => single_statement(statement.node("body")).map(Step::Statement),
        "ReturnStatement" => statement.node("argument").map(Step::Returned),
        _ => None,
    }
}

fn expression_of(statement: Node) -> Option<Node> {
    let mut step = Step::Statement(statement);
    for _ in 0..NESTING {
        step = inner_statement(step).unwrap_or(step);
    }
    match step {
        Step::Statement(statement) => statement
            .is("ExpressionStatement")
            .then(|| statement.node("expression"))
            .flatten(),
        Step::Returned(expression) => Some(expression),
    }
}

fn awaited(expression: Node) -> Option<Node> {
    if expression.is("AwaitExpression") {
        expression.node("argument")
    } else {
        Some(expression)
    }
}

/// `firstRelease`: the release call a statement makes, however it is nested.
pub fn first_release(statement: Node) -> Option<Node> {
    release_call(awaited(expression_of(statement)?)?)
}

/// `resetTarget`: what an assignment of an empty value or a `clear()` call resets.
fn reset_target(expression: Node) -> Option<Node> {
    if expression.is("AssignmentExpression") {
        let right = expression.node("right")?;
        let is_undefined = right.is("Identifier") && right.name().as_deref() == Some("undefined");
        return if is_undefined || RESET_VALUES.contains(&right.kind()) {
            expression.node("left")
        } else {
            None
        };
    }
    let call = unwrap_expression(expression);
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))?;
    (name_of(callee.node("property")).as_deref() == Some("clear")).then_some(callee)
}

/// `laterStep`: what a later statement releases or resets, as written. `text` reads the source of a node.
pub fn later_step(statement: Node, text: &dyn Fn(Node) -> String) -> Option<String> {
    let expression = expression_of(statement)?;
    if let Some(call) = awaited(expression).and_then(release_call) {
        return Some(format!("{}()", text(call.node("callee")?)));
    }
    reset_target(expression).map(text)
}
