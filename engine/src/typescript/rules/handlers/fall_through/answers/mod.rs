//! What gives the final answer of a function: a sent response, a called continuation or a rejected promise.
pub mod continuation;
pub mod response;

use super::File;
use super::conditions::bare;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

/// How much an answer says about the work after it: a success or an answer without a status may go on on purpose.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Weight {
    Plain,
    Success,
    Refusal,
}

const CONTEXTS: [&str; 2] = ["ctx", "context"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Response,
    Continuation,
    Rejection,
}

#[derive(Clone)]
pub struct Answer {
    pub text: String,
    pub name: String,
    pub channel: Channel,
    pub weight: Weight,
    /// The variable with the error that the answer passes on: `done(error)`.
    pub error: Option<String>,
}

/// The call an expression is, without `await`, `void`, optional chains and type wrappers.
pub fn call_of(expression: Node) -> Option<Node> {
    let mut inner = bare(expression);
    while inner.is("UnaryExpression") && inner.text("operator").as_deref() == Some("void") {
        inner = bare(inner.node("argument")?);
    }
    inner.is("CallExpression").then_some(inner)
}

/// Whether the identifier stands for a value: no property name and no key.
fn is_value_name(node: Node) -> bool {
    let Some(parent) = node.parent() else { return true };
    let is_member = parent.is("MemberExpression") && parent.node("property") == Some(node) && !parent.flag("computed");
    let is_key = parent.is("Property")
        && parent.node("key") == Some(node)
        && !parent.flag("computed")
        && !parent.flag("shorthand");
    !is_member && !is_key
}

/// The function a parameter named by the identifier belongs to, and its place in the list.
fn parameter_place<'s>(file: &File<'_, '_, 's>, identifier: Node<'s>) -> Option<(Node<'s>, usize)> {
    let function = file.parameter_of(identifier)?;
    let name = identifier.name()?;
    let place = function
        .nodes("params")
        .iter()
        .position(|param| is_identifier(Some(*param), &name))?;
    Some((function, place))
}

/// The place of a parameter of a `new Promise(..)` executor: 0 resolves, 1 rejects.
pub fn settles<'s>(file: &File<'_, '_, 's>, identifier: Node<'s>) -> Option<usize> {
    let (function, place) = parameter_place(file, identifier)?;
    let made = function
        .parent()
        .filter(|parent| parent.is("NewExpression") && is_identifier(parent.node("callee"), "Promise"))?;
    (made.nodes("arguments").first() == Some(&function) && place < 2).then_some(place)
}

fn is_answering<'s>(file: &File<'_, '_, 's>, identifier: Node<'s>) -> bool {
    identifier.is("Identifier")
        && is_value_name(identifier)
        && (file.is_response(identifier)
            || carries_response(file, identifier)
            || continuation::owner(file, identifier).is_some()
            || settles(file, identifier).is_some())
}

/// Whether a call answers in the wide sense that keeps later work silent: any status, a download, `resolve(..)`.
pub fn is_any_answer<'s>(file: &File<'_, '_, 's>, call: Node<'s>) -> bool {
    let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")) else {
        return false;
    };
    if callee.is("Identifier") {
        return continuation::owner(file, callee).is_some() || settles(file, callee).is_some();
    }
    response::sent_by(file, call, true).is_some()
}

/// Whether a `try` block does nothing before its answer: its `catch` only runs when the answer itself failed.
pub fn tries_to_answer<'s>(file: &File<'_, '_, 's>, block: Node<'s>) -> bool {
    let given = |statement: &Node<'s>| {
        statement
            .node("expression")
            .filter(|_| statement.is("ExpressionStatement"))
    };
    let answers = |statement: &Node<'s>| {
        given(statement)
            .and_then(call_of)
            .is_some_and(|call| is_any_answer(file, call))
    };
    let prepares = |statement: &Node<'s>| given(statement).is_some_and(|given| response::prepares(file, given));
    block
        .nodes("body")
        .iter()
        .find(|statement| answers(statement) || !prepares(statement))
        .is_some_and(answers)
}

/// Whether the name is a context that carries the response: `ctx` where the file uses `ctx.response`.
fn carries_response(file: &File, identifier: Node) -> bool {
    let name = identifier.name().filter(|name| CONTEXTS.contains(&name.as_ref()));
    name.is_some_and(|name| file.text.contains(&format!("{name}.res")))
}

/// Whether an argument passes on what can answer: the response itself, or a function that answers with it.
pub fn hands_on<'s>(file: &File<'_, '_, 's>, argument: Node<'s>) -> bool {
    std::iter::once(argument).chain(argument.subtree()).any(|node| {
        let is_object = node
            .parent()
            .is_some_and(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node));
        (is_answering(file, node) && !is_object) || is_any_answer(file, node)
    })
}

/// The final answer an expression gives, if the rule may report it.
pub fn answer_of<'s>(file: &File<'_, '_, 's>, expression: Node<'s>) -> Option<Answer> {
    let call = continuation::guarded_call(bare(expression)).or_else(|| call_of(expression))?;
    if let Some(root) = response::sent_by(file, call, false) {
        let name = root.name()?.into_owned();
        let weight = response::weight(file, call, &name);
        return Some(Answer {
            text: format!("{name} response"),
            name,
            channel: Channel::Response,
            weight,
            error: None,
        });
    }
    let callee = call.node("callee").filter(|callee| callee.is("Identifier"))?;
    let name = callee.name()?.into_owned();
    let given = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|given| given.is("Identifier"));
    let error = given.and_then(|given| given.name()).map(Cow::into_owned);
    if settles(file, callee) == Some(1) {
        return Some(Answer {
            text: format!("{name}()"),
            name,
            channel: Channel::Rejection,
            weight: Weight::Refusal,
            error,
        });
    }
    let weight = continuation::weight(file, call, callee)?;
    Some(Answer {
        text: format!("{name}()"),
        name,
        channel: Channel::Continuation,
        weight,
        error,
    })
}
