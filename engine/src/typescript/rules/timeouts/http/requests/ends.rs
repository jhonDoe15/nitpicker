//! `forms/request-ends.mts`: whether a request that is never answered still ends: a limit on its socket, or code that
//! destroys it and does not wait for the answer.
use crate::typescript::rules::security_values::{is_function_node, member_name, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::resolve_function;
use crate::typescript::rules::urls::values::string_value;
use std::collections::HashSet;

pub struct SentRequest<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    call: Node<'s>,
    /// The expressions that stand for the request: the call, its chain and the uses of what holds it.
    values: Vec<Node<'s>>,
    indexes: HashSet<u32>,
}

enum Step<'s> {
    Done(bool),
    Uses(Vec<Node<'s>>),
}

const ENDS: [&str; 2] = ["destroy", "abort"];
const BEFORE_ANSWER: [&str; 2] = ["socket", "finish"];

fn event_of(call: Node) -> Option<String> {
    string_value(call.list("arguments").first().copied().flatten())
}

fn function_name(node: Node) -> Option<Node> {
    if node.is("FunctionDeclaration") {
        return node.node("id");
    }
    node.parent()
        .filter(|parent| parent.is("VariableDeclarator"))?
        .node("id")
        .filter(|id| id.is("Identifier"))
}

fn member_read(value: Node) -> Option<String> {
    value
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(value))
        .and_then(member_name)
}

impl<'c, 'a, 's> SentRequest<'c, 'a, 's> {
    pub fn of(scopes: &'c Scopes<'a, 's>, call: Node<'s>, values: Vec<Node<'s>>) -> Self {
        let indexes = values.iter().map(|value| value.index).collect();
        SentRequest {
            scopes,
            call,
            values,
            indexes,
        }
    }

    fn called_on(&self, call: Node<'s>) -> bool {
        let owner = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"));
        owner.is_some_and(|owner| self.indexes.contains(&owner.index))
    }

    fn is_answer_listener(&self, node: Node<'s>) -> bool {
        let Some(call) = node
            .parent()
            .filter(|call| call.is("CallExpression") && call.node("callee") != Some(node))
        else {
            return false;
        };
        call == self.call
            || (self.called_on(call) && !event_of(call).is_some_and(|event| BEFORE_ANSWER.contains(&event.as_str())))
    }

    fn uses_of_function(&self, node: Node<'s>) -> Vec<Node<'s>> {
        let Some(name) = function_name(node) else {
            return Vec::new();
        };
        let references = variable_of(self.scopes, name)
            .map(|variable| self.scopes.references(variable))
            .unwrap_or_default();
        references
            .into_iter()
            .map(|reference| reference.identifier)
            .filter(|identifier| *identifier != name)
            .collect()
    }

    fn step_of(&self, node: Node<'s>) -> Step<'s> {
        let later: Vec<Node> = node
            .ancestors()
            .filter(|outer| is_function_node(*outer) && !outer.contains(self.call))
            .collect();
        if self.is_answer_listener(node) || later.iter().any(|outer| self.is_answer_listener(*outer)) {
            return Step::Done(false);
        }
        let Some(outermost) = later.last() else {
            return Step::Done(!self.indexes.contains(&node.index));
        };
        let uses = self.uses_of_function(*outermost);
        if uses.is_empty() {
            Step::Done(true)
        } else {
            Step::Uses(uses)
        }
    }

    fn runs_before_answer(&self, mut pending: Vec<Node<'s>>) -> bool {
        let mut at = 0;
        while let Some(node) = pending.get(at).copied() {
            at += 1;
            match self.step_of(node) {
                Step::Done(true) => return true,
                Step::Done(false) => {}
                Step::Uses(uses) => {
                    for each in uses {
                        if !pending.contains(&each) {
                            pending.push(each);
                        }
                    }
                }
            }
        }
        false
    }

    fn limits_socket(&self, value: Node<'s>) -> bool {
        let call = value
            .parent()
            .and_then(|member| member.parent())
            .filter(|call| call.is("CallExpression") && self.called_on(*call));
        let listener = call
            .filter(|call| event_of(*call).as_deref() == Some("socket"))
            .and_then(|call| call.list("arguments").get(1).copied().flatten());
        let body = resolve_function(self.scopes, listener).or(listener);
        body.is_some_and(|body| {
            body.subtree()
                .any(|node| node.is("MemberExpression") && member_name(node).as_deref() == Some("setTimeout"))
        })
    }
}

/// `endsWithoutAnswer`.
pub fn ends_without_answer(request: &SentRequest) -> bool {
    let limited = |value: &Node| member_read(*value).as_deref() == Some("setTimeout");
    let ended = request
        .values
        .iter()
        .copied()
        .filter(|value| member_read(*value).is_some_and(|name| ENDS.contains(&name.as_str())));
    request.values.iter().any(limited)
        || request.values.iter().any(|value| request.limits_socket(*value))
        || request.runs_before_answer(ended.collect())
}
