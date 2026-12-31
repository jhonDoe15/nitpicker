//! `no-send-without-return`: a branch gives the final answer of its function, and the function goes on to work that was
//! meant for the runs that have no answer yet.
mod answers;
mod branches;
mod conditions;
mod empty;
mod flags;
mod run;
mod work;

use super::walk::{enclosing_function, first_def, is_function, named_member};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use answers::{Answer, Channel, Weight, answer_of};
use branches::{Branch, Kind, awaited_catch, awaited_target, branch_around};
use conditions::{Conditions, bare, plain_text};
use run::state::{Fact, Stage, State, settled};
use run::{Exit, Met, Run};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const RULE: &str = "no-send-without-return";
/// The statements followed in one function before the rule stays silent about the rest of it.
const MOST_STEPS: usize = 100_000;
const RESPONSES: [&str; 3] = ["res", "response", "reply"];
const MESSAGES: &str = include_str!("messages.tsv");

pub struct File<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub text: &'c str,
    memory: Memory,
}

/// Answers kept for the whole file: many answers of one function ask the same.
#[derive(Default)]
struct Memory {
    verdicts: RefCell<HashMap<(Vec<u64>, String), Option<bool>>>,
    written: RefCell<HashMap<u32, Rc<HashSet<String>>>>,
    stages: RefCell<HashMap<(u32, Stage), Vec<Stage>>>,
    flags: OnceCell<HashSet<(u32, String)>>,
    steps: RefCell<HashMap<u32, usize>>,
}

impl<'s> File<'_, '_, 's> {
    pub fn definition(&self, identifier: Node<'s>) -> Option<Def<'s>> {
        first_def(self.scopes, identifier)
    }

    /// The function whose parameter the identifier names.
    pub fn parameter_of(&self, identifier: Node<'s>) -> Option<Node<'s>> {
        let definition = self.definition(identifier).filter(|_| identifier.is("Identifier"))?;
        (definition.kind == DefKind::Parameter).then_some(definition.node)
    }

    /// Whether the node is the response a function was given to answer with, not the one a request resolved to.
    pub fn is_response(&self, node: Node<'s>) -> bool {
        if !node.is("Identifier") || !node.name().is_some_and(|name| RESPONSES.contains(&name.as_ref())) {
            return false;
        }
        let call = |function: Node<'s>| {
            function
                .parent()
                .filter(|parent| parent.is("CallExpression"))?
                .node("callee")
        };
        self.parameter_of(node)
            .is_some_and(|function| call(function).and_then(named_member).as_deref() != Some("then"))
    }

    /// Whether the name holds what a `catch` or a `.catch(..)` callback caught.
    pub fn is_caught(&self, node: Node<'s>) -> bool {
        let caught = self.definition(node).filter(|_| node.is("Identifier"));
        caught.is_some_and(|definition| match definition.kind {
            DefKind::CatchClause => true,
            DefKind::Parameter => {
                let call = definition.node.parent().filter(|parent| parent.is("CallExpression"));
                call.and_then(|call| call.node("callee"))
                    .and_then(named_member)
                    .as_deref()
                    == Some("catch")
            }
            _ => false,
        })
    }

    pub fn function_around(&self, node: Node<'s>) -> Option<Node<'s>> {
        enclosing_function(node)
    }

    /// The names and members that running the node, or a function in it, may write.
    pub fn written(&self, node: Node<'s>) -> Rc<HashSet<String>> {
        if let Some(known) = self.memory.written.borrow().get(&node.index) {
            return Rc::clone(known);
        }
        let mut found = HashSet::new();
        for inner in std::iter::once(node).chain(node.subtree()) {
            let target = match inner.kind() {
                "AssignmentExpression" | "ForOfStatement" | "ForInStatement" => inner.node("left"),
                "UpdateExpression" => inner.node("argument"),
                "UnaryExpression" if inner.text("operator").as_deref() == Some("delete") => inner.node("argument"),
                "VariableDeclarator" => inner.node("id"),
                _ => None,
            };
            let Some(target) = target.filter(|target| !target.is("VariableDeclaration")).map(bare) else {
                continue;
            };
            if target.is("MemberExpression") {
                found.insert(plain_text(self.text, target));
            } else {
                for part in std::iter::once(target).chain(target.subtree()) {
                    if part.is("MemberExpression") {
                        found.insert(plain_text(self.text, part));
                    } else if part.is("Identifier") {
                        found.extend(part.name().map(Cow::into_owned));
                    }
                }
            }
        }
        let found = Rc::new(found);
        self.memory.written.borrow_mut().insert(node.index, Rc::clone(&found));
        found
    }

    /// What a `try` block was to set: members, and variables that hold nothing before it.
    pub fn set_by(&self, block: Node<'s>) -> Vec<String> {
        let function = self.function_around(block);
        let assigned = block
            .subtree()
            .filter(|node| node.is("AssignmentExpression") && self.function_around(*node) == function);
        let targets = assigned.filter_map(|node| node.node("left")).map(bare);
        targets
            .filter(|target| target.is("MemberExpression") || self.is_unset(*target))
            .map(|target| plain_text(self.text, target))
            .collect()
    }

    fn is_unset(&self, target: Node<'s>) -> bool {
        let declared = self
            .definition(target)
            .filter(|definition| target.is("Identifier") && definition.kind == DefKind::Variable);
        declared.is_some_and(|definition| {
            let init = definition.node.node("init").map(|init| plain_text(self.text, init));
            init.is_none_or(|init| matches!(init.as_str(), "null" | "undefined" | "false"))
        })
    }
}

/// The closest statement around a node in its own function, the node included.
pub fn enclosing_statement(node: Node) -> Option<Node> {
    let mut link = node;
    loop {
        if is_function(link) && link != node {
            return None;
        }
        if link.kind().ends_with("Statement") || link.is("VariableDeclaration") {
            return Some(link);
        }
        link = link.parent()?;
    }
}

struct Candidate<'s> {
    /// The statement that answers, or the expression a short callback gives back.
    place: Node<'s>,
    answer: Answer,
}

fn candidate<'s>(file: &File<'_, '_, 's>, node: Node<'s>) -> Option<Candidate<'s>> {
    let expression = match node.kind() {
        "ExpressionStatement" => node.node("expression")?,
        "ReturnStatement" => enclosing_function(node)
            .and_then(awaited_catch)
            .and_then(|_| node.node("argument"))?,
        "ArrowFunctionExpression" => node
            .node("body")
            .filter(|body| !body.is("BlockStatement") && awaited_catch(node).is_some())?,
        _ => return None,
    };
    let place = if is_function(node) { expression } else { node };
    answer_of(file, expression).map(|answer| Candidate { place, answer })
}

/// The last answer of each branch, with the strongest thing an answer of the branch says.
fn last_of_each_branch<'s>(file: &File<'_, '_, 's>, found: Vec<Candidate<'s>>) -> Vec<(Branch<'s>, Candidate<'s>)> {
    let mut last: Vec<(Branch, Candidate)> = Vec::new();
    let mut places: HashMap<u32, usize> = HashMap::new();
    for mut candidate in found {
        let Some(branch) = branch_around(file, candidate.place, &candidate.answer) else {
            continue;
        };
        if let Some(place) = places.get(&branch.arm.index) {
            let weight = last[*place].1.answer.weight.max(candidate.answer.weight);
            candidate.answer.weight = weight;
            last[*place].1 = candidate;
        } else {
            places.insert(branch.arm.index, last.len());
            last.push((branch, candidate));
        }
    }
    last
}

/// Whether some of the work is reached by a run without an answer, and nothing says the work is there on purpose.
fn is_meant_for_others(file: &File, answer: &Answer, branch: Branch, met: &Met) -> bool {
    let on_purpose = match answer.weight {
        Weight::Refusal => false,
        Weight::Success => !met.answers_again,
        Weight::Plain => !met.answers_again && met.keeps_an_answer_away,
    };
    let is_optional = || {
        !met.answers_again
            && (flags::is_too_late_check(file, branch, answer)
                || flags::stays_in_failure(file, branch, answer, &met.works))
    };
    if met.works.is_empty() || on_purpose || is_optional() {
        return false;
    }
    let mut all = Run::new(file, answer, branch);
    all.begun_counts = !met.answers_again;
    let function = file.function_around(branch.node);
    let body = function
        .and_then(|function| function.node("body"))
        .filter(|body| body.is("BlockStatement"));
    let Some(body) = body else { return false };
    all.list(&body.nodes("body"), vec![State::default()]);
    all.steps() < MOST_STEPS && met.works.iter().any(|statement| all.open.contains(statement))
}

/// What the outer function knows once the callback of the awaited `.catch(..)` is through.
fn after_callback<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, exits: Vec<Exit<'s>>) -> Vec<State> {
    let target = awaited_target(&branch);
    let written = target.map_or_default(|target| HashSet::from([plain_text(file.text, target)]));
    let states = exits.into_iter().map(|Exit { mut state, value }| {
        state.forget(&written);
        let Some(target) = target else { return state };
        let shown = plain_text(file.text, target);
        match value {
            Some(value) if answer_of(file, value).is_some_and(|answer| answer.channel == Channel::Response) => {
                let holds: Option<Rc<Fact>> = Conditions { file }.held(target);
                state.facts.extend(holds);
            }
            Some(value) if !conditions::is_nullish(bare(value)) => {}
            _ => {
                state.missing.insert(shown);
            }
        }
        state
    });
    settled(states.collect())
}

/// Which kind of branch lets the run of this answer go on to work, if one does.
fn falls_through<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, candidate: &Candidate<'s>) -> Option<Kind> {
    let answer = &candidate.answer;
    let function = enclosing_function(candidate.place)?;
    let outer = awaited_catch(function);
    let start = outer.and_then(|outer| {
        Run::new(file, answer, outer)
            .arrive(outer.node, State::default())
            .into_iter()
            .next()
    });
    let mut run = Run::new(file, answer, branch);
    if run.steps() > MOST_STEPS {
        return None;
    }
    let mut states = run.arrive(candidate.place, start.unwrap_or_default());
    for state in &mut states {
        state.stage = Stage::Answered;
    }
    let exits = if candidate.place.is("ExpressionStatement") {
        run.climb(candidate.place, states)
    } else {
        let value = if candidate.place.is("ReturnStatement") {
            candidate.place.node("argument")
        } else {
            Some(candidate.place)
        };
        states.into_iter().map(|state| Exit { state, value }).collect()
    };
    if branch.kind != Kind::Callback && is_meant_for_others(file, answer, branch, &run.met) {
        return Some(branch.kind);
    }
    let outer = outer?;
    let mut run = Run::new(file, answer, outer);
    let states = after_callback(file, outer, exits);
    run.climb(outer.node, states);
    is_meant_for_others(file, answer, outer, &run.met).then_some(Kind::Callback)
}

fn message(kind: Kind, answer: &Answer) -> String {
    let name = match (kind, answer.channel) {
        (Kind::Callback, _) => "callback",
        (Kind::If, Channel::Rejection) => "promise",
        (Kind::Catch, Channel::Rejection) => "promise-catch",
        (Kind::If, _) => "if",
        (Kind::Catch, _) => "catch",
    };
    let template = MESSAGES
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'));
    template.unwrap_or_default().replace("{text}", &answer.text)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let file = File {
        scopes,
        text: context.file.text,
        memory: Memory::default(),
    };
    let found: Vec<Candidate> = view.nodes().filter_map(|node| candidate(&file, node)).collect();
    let mut reports = Vec::new();
    for (branch, candidate) in last_of_each_branch(&file, found) {
        if let Some(kind) = falls_through(&file, branch, &candidate) {
            reports.push((
                candidate.place.start(),
                candidate.place.end(),
                message(kind, &candidate.answer),
            ));
        }
    }
    for (start, end, message) in reports {
        context.report_range(RULE, start, Some(end), message);
    }
}
