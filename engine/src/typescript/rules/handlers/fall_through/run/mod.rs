//! Follows the ways through a function, statement by statement, with what each way knows. The way of one answer shows
//! the work that still runs after it; all ways from the start show which statements are reached without an answer.
mod climb;
mod flow;
mod loops;
pub mod stages;
pub mod state;

use super::File;
use super::answers::{Answer, is_any_answer};
use super::branches::{Branch, Kind};
use super::conditions::{Conditions, bare, plain_text};
use super::work;
use crate::typescript::rules::support::view::Node;
pub use flow::{Exit, Flow, Jump, Met};
use state::{Stage, State, settled};
use std::collections::HashSet;

pub struct Run<'r, 'a, 's> {
    pub file: &'r File<'r, 'a, 's>,
    pub answer: &'r Answer,
    pub branch: Branch<'s>,
    counting: bool,
    quiet: usize,
    pub met: Met,
    /// The statements some way reaches without an answer.
    pub open: HashSet<u32>,
    last_answer: Option<u32>,
}

impl<'r, 'a, 's> Run<'r, 'a, 's> {
    pub fn new(file: &'r File<'r, 'a, 's>, answer: &'r Answer, branch: Branch<'s>) -> Self {
        Run {
            file,
            answer,
            branch,
            counting: false,
            quiet: 0,
            met: Met::default(),
            open: HashSet::new(),
            last_answer: None,
        }
    }

    fn conditions(&self) -> Conditions<'r, 'r, 's>
    where
        'a: 'r,
    {
        Conditions { file: self.file }
    }

    fn scope(&self) -> u32 {
        self.file.function_around(self.branch.node).unwrap_or(self.branch.node).index
    }

    /// The statements followed so far in the function of the branch.
    pub fn steps(&self) -> usize {
        self.file.memory.steps.borrow().get(&self.scope()).copied().unwrap_or_default()
    }

    /// Counts the work of an expression of this statement for the ways that have answered.
    fn count(&mut self, statement: Node<'s>, expression: Node<'s>, states: &[State]) {
        if !self.counting || self.quiet > 0 {
            return;
        }
        for state in states.iter().filter(|state| state.is_answered()) {
            let looked = work::Look { file: self.file, state, answer: self.answer };
            if looked.has_work(expression) {
                self.met.works.push(statement.index);
            }
            self.met.answers_again |= looked.answers(expression);
        }
    }

    fn evaluate(&mut self, statement: Node<'s>, expression: Node<'s>, states: Vec<State>) -> Vec<State> {
        self.count(statement, expression, &states);
        self.pass(expression, states)
    }

    /// The states after an expression: whether it answered, and what its writes make uncertain.
    fn pass(&self, expression: Node<'s>, states: Vec<State>) -> Vec<State> {
        let written = self.file.written(expression);
        let after = states.into_iter().flat_map(|state| {
            stages::after(self.file, expression, state.stage)
                .into_iter()
                .map(move |stage| State { stage, ..state.clone() })
        });
        after
            .map(|mut state| {
                state.forget(&written);
                state
            })
            .collect()
    }

    fn assign(&self, target: Node<'s>, value: Option<Node<'s>>, states: &mut [State]) {
        if !target.is("Identifier") && !target.is("MemberExpression") {
            return;
        }
        if let Some(fact) = self.conditions().assigned(target, value) {
            states.iter_mut().for_each(|state| state.learn(fact.clone()));
        }
    }

    fn declaration(&mut self, statement: Node<'s>, mut states: Vec<State>) -> Vec<State> {
        for declarator in statement.nodes("declarations") {
            let init = declarator.node("init");
            if let Some(init) = init {
                states = self.evaluate(statement, init, states);
            }
            let written = self.file.written(declarator);
            states.iter_mut().for_each(|state| state.forget(&written));
            if let Some(target) = declarator.node("id") {
                self.assign(target, init, &mut states);
            }
        }
        states
    }

    fn expression(&mut self, statement: Node<'s>, states: Vec<State>) -> Vec<State> {
        let Some(expression) = statement.node("expression") else { return states };
        let mut states = self.evaluate(statement, expression, states);
        if expression.is("AssignmentExpression")
            && expression.text("operator").as_deref() == Some("=")
            && let Some(target) = expression.node("left")
        {
            self.assign(target, expression.node("right"), &mut states);
        }
        let ends = plain_text(self.file.text, bare(expression)).starts_with("process.exit(");
        if ends { Vec::new() } else { states }
    }

    /// The ways that go into the branch where the condition holds, and those where it fails.
    fn split(&mut self, statement: Node<'s>, test: Node<'s>, states: &[State]) -> (Vec<State>, Vec<State>) {
        let (mut held, mut failed) = (Vec::new(), Vec::new());
        for state in states {
            let verdict = self.conditions().verdict(test, state);
            if verdict.is_some() && self.counting && !self.met.keeps_an_answer_away {
                self.met.keeps_an_answer_away = self.answers_after(statement);
            }
            for (holds, side) in [(true, &mut held), (false, &mut failed)] {
                if verdict != Some(!holds) {
                    side.push(self.assume(test, holds, state));
                }
            }
        }
        (settled(held), settled(failed))
    }

    /// Whether an answer stands in or after a statement of the function, outside a `catch`.
    fn answers_after(&mut self, statement: Node<'s>) -> bool {
        if let Some(last) = self.last_answer {
            return last >= statement.start();
        }
        let function = self.file.function_around(statement);
        let scope = function.and_then(|function| function.node("body")).unwrap_or(statement);
        let of_function = |node: &Node<'s>| self.file.function_around(*node) == function;
        let caught = |node: Node<'s>| {
            node.ancestors().take_while(|parent| *parent != scope).any(|parent| parent.is("CatchClause"))
        };
        let answers =
            scope.subtree().filter(|node| is_any_answer(self.file, *node) && of_function(node) && !caught(*node));
        let last = answers.map(|node| node.start()).max().unwrap_or_default();
        self.last_answer = Some(last);
        last >= statement.start()
    }

    fn if_statement(&mut self, statement: Node<'s>, states: Vec<State>) -> Flow<'s> {
        let Some(test) = statement.node("test") else { return Flow::to(states) };
        if work::awaits(test) {
            self.count(statement, test, &states);
        }
        let mut states = self.pass(test, states);
        if self.branch.node == statement {
            take_back(&mut states);
        }
        let (held, failed) = self.split(statement, test, &states);
        let mut flow = Flow::default();
        let mut next = self.arm(statement.node("consequent"), held, &mut flow);
        next.extend(self.arm(statement.node("alternate"), failed, &mut flow));
        flow.next = settled(next);
        flow
    }

    fn arm(&mut self, arm: Option<Node<'s>>, states: Vec<State>, flow: &mut Flow<'s>) -> Vec<State> {
        let Some(arm) = arm.filter(|_| !states.is_empty()) else { return states };
        let left = self.statement(arm, states);
        flow.leave(left)
    }

    /// The ways into a `catch`: what the `try` was to set is missing.
    pub fn into_handler(&self, statement: Node<'s>, states: Vec<State>) -> Vec<State> {
        let Some(block) = statement.node("block") else { return states };
        let written = self.file.written(block);
        let unset = self.file.set_by(block);
        let enter = |mut state: State| {
            state.forget(&written);
            state.missing.extend(unset.iter().cloned());
            state
        };
        states.into_iter().map(enter).collect()
    }

    fn try_statement(&mut self, statement: Node<'s>, states: Vec<State>) -> Flow<'s> {
        let mut flow = Flow::default();
        let caught = self.into_handler(statement, states.clone());
        let mut next = self.arm(statement.node("block"), states, &mut flow);
        if let Some(body) = statement.node("handler").and_then(|handler| handler.node("body")) {
            self.quiet += 1;
            next.extend(self.arm(Some(body), caught, &mut flow));
            self.quiet -= 1;
        }
        flow.next = settled(next);
        self.finish(statement, flow)
    }

    /// Runs the `finally` of a `try`, whose work is there for every way.
    fn finish(&mut self, statement: Node<'s>, mut flow: Flow<'s>) -> Flow<'s> {
        let Some(finalizer) = statement.node("finalizer") else { return flow };
        let next = std::mem::take(&mut flow.next);
        self.quiet += 1;
        flow.next = self.arm(Some(finalizer), next, &mut flow);
        self.quiet -= 1;
        flow
    }

    pub fn list(&mut self, statements: &[Node<'s>], states: Vec<State>) -> Flow<'s> {
        let mut flow = Flow::to(states);
        for statement in statements {
            if flow.next.is_empty() {
                break;
            }
            let states = std::mem::take(&mut flow.next);
            let left = self.statement(*statement, states);
            flow.next = flow.leave(left);
        }
        flow
    }

    pub fn statement(&mut self, statement: Node<'s>, mut states: Vec<State>) -> Flow<'s> {
        if states.iter().any(|state| state.stage == Stage::Open) {
            self.open.insert(statement.index);
        }
        if self.branch.node == statement && self.branch.kind != Kind::If {
            take_back(&mut states);
            self.open.insert(statement.index);
        }
        *self.file.memory.steps.borrow_mut().entry(self.scope()).or_default() += states.len();
        match statement.kind() {
            "ExpressionStatement" => Flow::to(self.expression(statement, states)),
            "VariableDeclaration" => Flow::to(self.declaration(statement, states)),
            "BlockStatement" => self.list(&statement.nodes("body"), states),
            "IfStatement" => self.if_statement(statement, states),
            "TryStatement" => self.try_statement(statement, states),
            "ReturnStatement" => self.return_statement(statement, states),
            "ThrowStatement" => Flow::default(),
            "BreakStatement" | "ContinueStatement" => {
                let label = statement.node("label").and_then(|label| label.name()).map(|name| name.into_owned());
                let breaks = statement.is("BreakStatement");
                let jumps = states.into_iter().map(|state| Jump { breaks, label: label.clone(), state }).collect();
                Flow { jumps, ..Flow::default() }
            }
            "SwitchStatement" => self.switch_statement(statement, states),
            "LabeledStatement" => {
                let body = statement.node("body").map_or_else(Flow::default, |body| self.statement(body, states));
                self.after_label(statement, body)
            }
            "WhileStatement" | "DoWhileStatement" | "ForStatement" | "ForInStatement" | "ForOfStatement" => {
                self.loop_statement(statement, states)
            }
            _ => Flow::to(states),
        }
    }

    fn return_statement(&mut self, statement: Node<'s>, mut states: Vec<State>) -> Flow<'s> {
        let value = statement.node("argument");
        if let Some(value) = value {
            let test = self.branch.node.node("test").filter(|_| self.branch.kind == Kind::If);
            if !test.is_some_and(|test| self.conditions().repeats(value, test)) {
                self.count(statement, value, &states);
            }
            states = self.pass(value, states);
        }
        Flow { exits: states.into_iter().map(|state| Exit { state, value }).collect(), ..Flow::default() }
    }
}

/// A function that got the response before the branch did not answer: the branch still does.
fn take_back(states: &mut [State]) {
    for state in states.iter_mut().filter(|state| state.stage == Stage::Handed) {
        state.stage = Stage::Open;
    }
}
