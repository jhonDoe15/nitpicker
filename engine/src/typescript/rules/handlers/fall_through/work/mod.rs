//! What counts as work after an answer: a call, `new`, `await`, or a write to something that outlives the function.
mod quiet;

use super::File;
use super::answers::{Answer, Channel, continuation, is_any_answer, response, settles};
use super::conditions::{Conditions, bare, plain_text};
use super::empty;
use super::run::state::State;
use crate::typescript::rules::handlers::walk::{any_inside, is_function, named_member};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const THROWS_ON_NOTHING: [&str; 2] = ["JSON.parse", "Buffer.from"];

/// Whether an expression waits for something outside the functions in it.
pub fn awaits(expression: Node) -> bool {
    any_inside(expression, |node| node.is("AwaitExpression"))
}

/// An expression seen by one run that has answered.
pub struct Look<'l, 'a, 's> {
    pub file: &'l File<'l, 'a, 's>,
    pub state: &'l State,
    pub answer: &'l Answer,
}

impl<'l, 'a: 'l, 's> Look<'l, 'a, 's> {
    /// The operands the run evaluates, when the expression chooses between them.
    fn chosen(&self, node: Node<'s>) -> Option<Vec<Node<'s>>> {
        let conditions = Conditions { file: self.file };
        if node.is("ConditionalExpression") {
            let test = node.node("test")?;
            let verdict = conditions.verdict(test, self.state);
            let arms = [(node.node("consequent"), true), (node.node("alternate"), false)];
            let taken = arms
                .into_iter()
                .filter(|(_, holds)| verdict != Some(!holds))
                .filter_map(|(arm, _)| arm);
            return Some(std::iter::once(test).chain(taken).collect());
        }
        let stops_when = match node
            .text("operator")
            .as_deref()
            .filter(|_| node.is("LogicalExpression"))?
        {
            "&&" => false,
            "||" => true,
            _ => return None,
        };
        let left = node.node("left")?;
        let goes_on = conditions.verdict(left, self.state) != Some(stops_when);
        Some(
            std::iter::once(left)
                .chain(node.node("right").filter(|_| goes_on))
                .collect(),
        )
    }

    fn any_chosen(&self, node: Node<'s>, test: &dyn Fn(Node<'s>) -> bool) -> bool {
        let below = self.chosen(node).unwrap_or_else(|| node.children());
        below.into_iter().any(test)
    }

    /// Whether the run gives an answer again in the expression. `res.end()` with nothing in it only closes.
    pub fn answers(&self, node: Node<'s>) -> bool {
        if is_function(node) {
            return false;
        }
        (is_any_answer(self.file, node) && !response::only_closes(self.file, node) && !self.ends_the_step(node))
            || self.any_chosen(node, &|child| self.answers(child))
    }

    pub fn has_work(&self, node: Node<'s>) -> bool {
        match node.kind() {
            _ if is_function(node) => false,
            "NewExpression" => !quiet::is_value(self.file, node) || self.any_argument_works(node),
            "TaggedTemplateExpression" | "ImportExpression" | "YieldExpression" => true,
            "AwaitExpression" => {
                let awaited = node.node("argument").map(bare);
                awaited.is_none_or(|awaited| !awaited.is("CallExpression") || self.has_work(awaited))
            }
            "CallExpression" => self.call_works(node),
            _ => self.changes_more(node) || self.any_chosen(node, &|child| self.has_work(child)),
        }
    }

    /// Whether the node writes to something that is still there after the function.
    fn changes_more(&self, node: Node<'s>) -> bool {
        let (field, value) = match node.kind() {
            "AssignmentExpression" => ("left", node.node("right")),
            "UpdateExpression" => ("argument", None),
            "UnaryExpression" if node.text("operator").as_deref() == Some("delete") => ("argument", None),
            _ => return false,
        };
        node.node(field).is_some_and(|target| self.outlives(target, value))
    }

    fn any_argument_works(&self, call: Node<'s>) -> bool {
        call.nodes("arguments")
            .into_iter()
            .any(|argument| self.has_work(argument))
    }

    fn call_works(&self, call: Node<'s>) -> bool {
        let settling = call
            .node("callee")
            .filter(|callee| callee.is("Identifier"))
            .and_then(|callee| settles(self.file, callee));
        if settling.is_some() {
            let given = call.nodes("arguments");
            return match self.answer.channel {
                Channel::Rejection => given.into_iter().any(|argument| self.throws_on_missing(argument)),
                _ => self.any_argument_works(call),
            };
        }
        if self.ends_the_step(call) || empty::is_over_nothing(self.file, call, self.state) {
            return false;
        }
        if quiet::is_quiet(self.file, call) {
            return call.nodes("arguments").into_iter().any(awaits);
        }
        if quiet::is_value(self.file, call) {
            let object = call.node("callee").and_then(|callee| callee.node("object"));
            return self.any_argument_works(call) || object.is_some_and(|object| self.has_work(object));
        }
        true
    }

    /// `done(error)` without an error after a sent response: it ends a step of a list of tasks, not the request.
    fn ends_the_step(&self, call: Node<'s>) -> bool {
        let given = call.nodes("arguments");
        self.answer.channel == Channel::Response
            && call.is("CallExpression")
            && call.node("callee").is_some_and(|callee| {
                callee.name().as_deref() != Some("next") && continuation::owner(self.file, callee).is_some()
            })
            && matches!(given.as_slice(), [error] if error.is("Identifier")
                && Conditions { file: self.file }.verdict(*error, self.state) == Some(false))
    }

    fn is_absent(&self, node: Node<'s>) -> bool {
        node.name()
            .is_some_and(|name| node.is("Identifier") && self.state.absent.contains(name.as_ref()))
    }

    /// Whether evaluating the expression throws because the result of the failed call is missing.
    fn throws_on_missing(&self, node: Node<'s>) -> bool {
        if is_function(node) {
            return false;
        }
        let object = node
            .node("object")
            .map(bare)
            .filter(|_| node.is("MemberExpression") && !node.flag("optional"));
        let reads = object.is_some_and(|object| self.is_absent(object));
        let parses = node.is("CallExpression")
            && node
                .node("callee")
                .is_some_and(|callee| THROWS_ON_NOTHING.contains(&plain_text(self.file.text, callee).as_str()))
            && node
                .nodes("arguments")
                .first()
                .is_some_and(|first| self.is_absent(bare(*first)));
        reads || parses || self.any_chosen(node, &|child| self.throws_on_missing(child))
    }

    /// Whether a write is still there when the function is done. A flag set to `true` or `false` is no work.
    fn outlives(&self, target: Node<'s>, value: Option<Node<'s>>) -> bool {
        let target = bare(target);
        if target.is("Identifier") {
            let is_flag =
                value.is_some_and(|value| matches!(plain_text(self.file.text, value).as_str(), "true" | "false"));
            return !is_flag && !self.is_local(target);
        }
        if !target.is("MemberExpression") {
            return false;
        }
        let mut root = target;
        while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
            root = bare(object);
        }
        match root.kind() {
            "Identifier" => !self.is_local(root) || self.file.parameter_of(root).is_some(),
            "ThisExpression" => true,
            _ => named_member(target).is_some(),
        }
    }

    /// Whether the name is declared in the function that writes it.
    fn is_local(&self, name: Node<'s>) -> bool {
        let Some(definition) = self.file.definition(name) else {
            return false;
        };
        let declared = if definition.kind == DefKind::Parameter {
            Some(definition.node)
        } else {
            self.file.function_around(definition.name)
        };
        definition.kind != DefKind::ImportBinding && declared == self.file.function_around(name)
    }
}
