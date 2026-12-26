//! The branch an answer belongs to: an arm of an `if`, a `catch`, or the callback of an awaited `.catch(..)`.
use super::File;
use super::answers::{Answer, Channel};
use super::conditions::{bare, is_open_check};
use super::flags::{is_answered_flag, needed};
use crate::typescript::rules::handlers::walk::{is_function, named_member};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;

const ORDINARY: [&str; 3] = ["locals", "statusCode", "getHeader"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    If,
    Catch,
    Callback,
}

#[derive(Clone, Copy)]
pub struct Branch<'s> {
    pub kind: Kind,
    /// The `if`, the `try` or the statement that awaits the callback.
    pub node: Node<'s>,
    /// What the answer leaves when it goes on: the arm, the handler or the callback.
    pub arm: Node<'s>,
}

enum Asks {
    Nothing,
    WhetherOpen,
    Something,
}

/// What a condition asks about the response or the callback that the branch answers with. In `error && callback` the
/// error is a reason of its own when the condition holds.
fn asked<'s>(file: &File<'_, '_, 's>, (test, holds): (Node<'s>, bool), answer: &Answer) -> Asks {
    let within = |part: Node<'s>| std::iter::once(part).chain(part.subtree());
    let nodes = || within(test);
    let mentions = |node: &Node<'s>| {
        node.is("Identifier") && node.name().as_deref() == Some(&answer.name) && file.parameter_of(*node).is_some()
    };
    let in_markup = |node: &Node<'s>| {
        node.is("JSXIdentifier")
            && node.name().as_deref() == Some(&answer.name)
            && node.parent().is_some_and(|parent| parent.is("JSXNamespacedName"))
    };
    if nodes().any(|node| is_answered_flag(file, node, answer)) {
        return Asks::WhetherOpen;
    }
    if answer.channel != Channel::Response {
        let is_only_check = nodes().any(|node| mentions(&node))
            && !(holds
                && needed(test, true)
                    .into_iter()
                    .any(|(part, _)| !within(part).any(|node| mentions(&node))));
        return if is_only_check {
            Asks::WhetherOpen
        } else {
            Asks::Nothing
        };
    }
    if nodes().any(|node| is_open_check(file, node)) {
        return Asks::WhetherOpen;
    }
    let ordinary = |node: Node| {
        let member = node
            .parent()
            .filter(|parent| parent.node("object") == Some(node))
            .and_then(named_member);
        member.is_some_and(|name| ORDINARY.contains(&name.as_str()))
    };
    if nodes().any(|node| in_markup(&node) || (mentions(&node) && !ordinary(node))) {
        Asks::Something
    } else {
        Asks::Nothing
    }
}

/// The closest branch around a node within its function. A check whether the answer is still open is no branch, and a
/// condition that asks anything else of the response leaves the answer alone.
pub fn branch_around<'s>(file: &File<'_, '_, 's>, node: Node<'s>, answer: &Answer) -> Option<Branch<'s>> {
    let mut link = node;
    while let Some(parent) = link.parent().filter(|_| !is_function(link)) {
        if parent.is("IfStatement") && parent.node("test") != Some(link) {
            match asked(
                file,
                (parent.node("test")?, parent.node("consequent") == Some(link)),
                answer,
            ) {
                Asks::Nothing => {
                    return Some(Branch {
                        kind: Kind::If,
                        node: parent,
                        arm: link,
                    });
                }
                Asks::Something => return None,
                Asks::WhetherOpen => {}
            }
        }
        if parent.is("CatchClause") {
            return Some(Branch {
                kind: Kind::Catch,
                node: parent.parent()?,
                arm: parent,
            });
        }
        link = parent;
    }
    awaited_catch(link)
}

/// The branch of a `.catch(..)` callback whose promise a statement of the outer function awaits.
pub fn awaited_catch(function: Node) -> Option<Branch> {
    let call = function.parent().filter(|parent| parent.is("CallExpression"))?;
    let place = call
        .nodes("arguments")
        .iter()
        .position(|argument| *argument == function)?;
    let method = named_member(call.node("callee")?)?;
    if !matches!((method.as_str(), place), ("catch", 0) | ("then", 1)) {
        return None;
    }
    let mut promise = call;
    while let Some(member) = promise
        .parent()
        .filter(|parent| named_member(*parent).as_deref() == Some("finally"))
    {
        promise = member.parent().filter(|parent| parent.is("CallExpression"))?;
    }
    let holder = promise
        .ancestors()
        .find(|parent| bare(*parent) != promise || parent.is("AwaitExpression"))?;
    let awaited = holder.is("AwaitExpression").then_some(holder)?;
    let statement = super::enclosing_statement(awaited)?;
    let goes_on = matches!(statement.kind(), "ExpressionStatement" | "VariableDeclaration");
    goes_on.then_some(Branch {
        kind: Kind::Callback,
        node: statement,
        arm: function,
    })
}

/// The name that gets the value of the awaited promise: `const post = await ..`, `post = await ..`.
pub fn awaited_target<'s>(branch: &Branch<'s>) -> Option<Node<'s>> {
    let awaited = branch.arm.ancestors().find(|parent| parent.is("AwaitExpression"))?;
    let holder = awaited.ancestors().find(|parent| bare(*parent) != bare(awaited))?;
    let field = match holder.kind() {
        "VariableDeclarator" => "id",
        "AssignmentExpression" => "left",
        _ => return None,
    };
    holder
        .node(field)
        .filter(|target| name_of(Some(*target)).is_some() || target.is("MemberExpression"))
}
