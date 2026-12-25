//! Where one failure ends up: the exits a handler can reach with it, and the answer a test gives for it.
use super::plain_steps::has_plain_steps;
use super::read_names::{is_defined_in, reads_any};
use super::service_failures::{Failure, comparison_verdict, equals, named_verdict, presence_verdict, search_verdict};
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::client_retries::built_clients::resolve_function;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::retry_loops::descendants;
use crate::typescript::rules::writes::syntax::{constant_initializer, unwrapped};
use std::cell::Cell;
use std::rc::Rc;

/// `Either` when the test does not depend on the failure, `Unknown` when it does in a way this file does not show.
#[derive(Clone, Copy, PartialEq)]
pub enum Answer {
    Yes,
    No,
    Either,
    Unknown,
}

pub struct Reading<'r, 'c, 'a, 'v> {
    pub file: &'r File<'c, 'a, 'v>,
    pub failure: &'r Failure,
    pub sources: Vec<Node<'v>>,
    pub bail: Option<String>,
    pub steps: usize,
    pub budget: Rc<Cell<usize>>,
}

#[derive(Default)]
pub struct Paths<'v> {
    pub goes_on: bool,
    unknown: bool,
    pub exits: Vec<Node<'v>>,
}

const EXITS: [&str; 4] = [
    "BreakStatement",
    "ContinueStatement",
    "ReturnStatement",
    "ThrowStatement",
];
const MAX_STEPS: usize = 4;

impl From<bool> for Answer {
    fn from(holds: bool) -> Answer {
        if holds { Answer::Yes } else { Answer::No }
    }
}

impl Answer {
    fn opposite(self) -> Answer {
        match self {
            Answer::Yes => Answer::No,
            Answer::No => Answer::Yes,
            other => other,
        }
    }

    fn merged(answers: &[Answer]) -> Answer {
        match answers.first() {
            None => Answer::Unknown,
            Some(_) if answers.contains(&Answer::Unknown) => Answer::Unknown,
            Some(first) if answers.iter().all(|answer| answer == first) => *first,
            Some(_) => Answer::Either,
        }
    }

    fn of(verdict: Option<bool>) -> Answer {
        verdict.map_or(Answer::Unknown, Answer::from)
    }
}

impl<'v> Paths<'v> {
    fn going_on() -> Paths<'v> {
        Paths {
            goes_on: true,
            ..Paths::default()
        }
    }

    fn unknown() -> Paths<'v> {
        Paths {
            unknown: true,
            ..Paths::default()
        }
    }

    fn joined(self, other: Paths<'v>) -> Paths<'v> {
        let exits = self.exits.into_iter().chain(other.exits).collect();
        Paths {
            goes_on: self.goes_on || other.goes_on,
            unknown: self.unknown || other.unknown,
            exits,
        }
    }
}

fn has_exit(node: Node) -> bool {
    descendants(node).into_iter().any(|each| EXITS.contains(&each.kind()))
}

impl<'r, 'c, 'a, 'v> Reading<'r, 'c, 'a, 'v> {
    fn deeper(&self, sources: Vec<Node<'v>>) -> Reading<'r, 'c, 'a, 'v> {
        Reading {
            file: self.file,
            failure: self.failure,
            sources,
            bail: self.bail.clone(),
            steps: self.steps + 1,
            budget: self.budget.clone(),
        }
    }

    fn logical_answer(&self, node: Node<'v>) -> Answer {
        let operator = node.text("operator").unwrap_or_default();
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
            return Answer::Unknown;
        };
        if operator == "??" {
            return Answer::Unknown;
        }
        let decides = if operator == "&&" { Answer::No } else { Answer::Yes };
        let answers = [self.answer_of(left), self.answer_of(right)];
        if answers.contains(&decides) {
            return decides;
        }
        if answers.iter().all(|answer| *answer == decides.opposite()) {
            return decides.opposite();
        }
        Answer::merged(&[answers[0], answers[1], Answer::Either])
    }

    fn called_answer(&self, node: Node<'v>) -> Answer {
        let arguments = node.nodes("arguments");
        let Some(callee) = node.node("callee") else {
            return Answer::Unknown;
        };
        if let Some(first) = arguments
            .first()
            .filter(|_| callee.is("Identifier") && callee.name().as_deref() == Some("Boolean"))
        {
            return self.answer_of(*first);
        }
        let Some(called) = resolve_function(self.file, unwrapped(callee)).filter(|called| is_function(*called)) else {
            return Answer::of(search_verdict(self.file, node, self.failure));
        };
        if arguments
            .iter()
            .any(|argument| argument.is("Literal") && matches!(argument.get("value"), Value::Bool(_)))
        {
            return Answer::Unknown;
        }
        let given = called.nodes("params").into_iter().zip(arguments);
        let sources = given
            .filter(|(_, argument)| reads_any(self.file, *argument, &self.sources))
            .map(|(param, _)| param);
        match self.deeper_answer(sources.collect(), called) {
            Answer::Unknown => Answer::of(named_verdict(callee, self.failure)),
            answer => answer,
        }
    }

    fn deeper_answer(&self, sources: Vec<Node<'v>>, called: Node<'v>) -> Answer {
        Reading {
            steps: self.steps,
            ..self.deeper(sources)
        }
        .function_answer(called)
    }

    pub fn answer_of(&self, test: Node<'v>) -> Answer {
        let node = unwrapped(test);
        match node.kind() {
            "Literal" => {
                if let Value::Bool(holds) = node.get("value") {
                    return Answer::from(holds);
                }
            }
            "UnaryExpression" if node.text("operator").as_deref() == Some("!") => {
                return node
                    .node("argument")
                    .map_or(Answer::Unknown, |argument| self.answer_of(argument).opposite());
            }
            "LogicalExpression" => return self.logical_answer(node),
            _ => {}
        }
        if !reads_any(self.file, node, &self.sources) {
            return Answer::Either;
        }
        match node.kind() {
            "BinaryExpression" => Answer::of(comparison_verdict(self.file, node, self.failure)),
            "CallExpression" => self.called_answer(node),
            "MemberExpression" => Answer::of(presence_verdict(node, self.failure)),
            "Identifier" => self.named_answer(node),
            _ => Answer::Unknown,
        }
    }

    fn named_answer(&self, node: Node<'v>) -> Answer {
        if let Some(value) = constant_initializer(self.file.scopes, node).filter(|_| self.steps < MAX_STEPS) {
            return self.deeper(self.sources.clone()).answer_of(value);
        }
        if self
            .sources
            .iter()
            .any(|source| is_defined_in(self.file, node, *source))
        {
            return Answer::Yes;
        }
        Answer::of(named_verdict(node, self.failure))
    }

    fn is_plain(&self, node: Node<'v>) -> bool {
        !has_exit(node) && has_plain_steps(self.file, node)
    }

    fn if_paths(&self, node: Node<'v>) -> Paths<'v> {
        let Some(test) = node.node("test").filter(|_| !self.is_plain(node)) else {
            return Paths::going_on();
        };
        let taken = || {
            node.node("consequent")
                .map_or_else(Paths::going_on, |branch| self.paths_of(&[branch]))
        };
        let other = || {
            node.node("alternate")
                .map_or_else(Paths::going_on, |branch| self.paths_of(&[branch]))
        };
        match self.answer_of(test) {
            Answer::Yes => taken(),
            Answer::No => other(),
            Answer::Either => taken().joined(other()),
            Answer::Unknown => Paths::unknown(),
        }
    }

    fn switch_paths(&self, node: Node<'v>) -> Paths<'v> {
        let Some(value) = node.node("discriminant") else {
            return Paths::unknown();
        };
        if !reads_any(self.file, value, &self.sources) {
            return if self.is_plain(node) {
                Paths::going_on()
            } else {
                Paths::unknown()
            };
        }
        let cases = node.nodes("cases");
        let verdict = |case: &Node<'v>| {
            case.node("test")
                .map_or(Some(false), |test| equals(self.file, value, test, self.failure))
        };
        let verdicts: Vec<_> = cases.iter().map(verdict).collect();
        if verdicts.contains(&None) {
            return Paths::unknown();
        }
        let chosen = verdicts.iter().position(|verdict| *verdict == Some(true));
        let start = chosen.or_else(|| cases.iter().position(|case| case.node("test").is_none()));
        let run = start.map(|start| &cases[start..]).unwrap_or_default();
        let statements: Vec<_> = run.iter().flat_map(|case| case.nodes("consequent")).collect();
        let paths = self.paths_of(&statements);
        let (breaks, exits): (Vec<_>, Vec<_>) = paths.exits.into_iter().partition(|exit| exit.is("BreakStatement"));
        Paths {
            goes_on: paths.goes_on || !breaks.is_empty(),
            unknown: paths.unknown,
            exits,
        }
    }

    fn is_bail(&self, node: Node) -> bool {
        let call = node
            .node("expression")
            .filter(|call| node.is("ExpressionStatement") && call.is("CallExpression"));
        let callee = call
            .and_then(|call| call.node("callee"))
            .filter(|callee| callee.is("Identifier"));
        self.bail.is_some() && callee.and_then(|callee| callee.name()).as_deref() == self.bail.as_deref()
    }

    fn statement_paths(&self, node: Node<'v>) -> Paths<'v> {
        if EXITS.contains(&node.kind()) || self.is_bail(node) {
            return Paths {
                exits: vec![node],
                ..Paths::default()
            };
        }
        match node.kind() {
            "BlockStatement" => self.paths_of(&node.nodes("body")),
            "IfStatement" => self.if_paths(node),
            "SwitchStatement" => self.switch_paths(node),
            _ if self.is_plain(node) => Paths::going_on(),
            _ => Paths::unknown(),
        }
    }

    pub fn paths_of(&self, statements: &[Node<'v>]) -> Paths<'v> {
        let mut found = Paths::default();
        for statement in statements {
            let paths = self.statement_paths(*statement);
            let goes_on = paths.goes_on;
            found = found.joined(Paths {
                goes_on: false,
                ..paths
            });
            if !goes_on {
                return found;
            }
        }
        found.joined(Paths::going_on())
    }

    pub fn function_answer(&self, function: Node<'v>) -> Answer {
        let next = self.deeper(self.sources.clone());
        let left = self.budget.get();
        self.budget.set(left.saturating_sub(1));
        let Some(body) = function.node("body").filter(|_| next.steps <= MAX_STEPS && left > 0) else {
            return Answer::Unknown;
        };
        if !body.is("BlockStatement") {
            return next.answer_of(body);
        }
        let paths = next.paths_of(&body.nodes("body"));
        let returned = |exit: &Node<'v>| exit.node("argument").filter(|_| exit.is("ReturnStatement"));
        let answers = paths
            .exits
            .iter()
            .map(|exit| returned(exit).map_or(Answer::No, |value| next.answer_of(value)));
        let answers: Vec<_> = answers.chain(paths.goes_on.then_some(Answer::No)).collect();
        if paths.unknown {
            Answer::Unknown
        } else {
            Answer::merged(&answers)
        }
    }
}
