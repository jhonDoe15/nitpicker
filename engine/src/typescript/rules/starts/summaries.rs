//! What each function leaves running: its own starts and those of the project functions it calls, taken to a
//! fixed point, so that recursion and long call chains need no depth limit. Of several implementations only the
//! kinds of start that every one of them makes count.
use super::Start;
use super::calls::{Effect, Indexes, effect};
use super::listeners::{self, Listeners};
use crate::typescript::rules::effects::callees::implementations::{Index, index};
use crate::typescript::rules::effects::callees::test_sources::TestSources;
use crate::typescript::rules::effects::flow::{is_class_like, is_function_like, runs_with_caller};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::collections::HashMap;
use std::rc::Rc;

/// How many starts a summary keeps of each sort, so that kept handles never push out the others.
const MOST: usize = 32;

struct Node {
    direct: Vec<Start>,
    edges: Vec<(String, Vec<String>)>,
}

#[derive(Default)]
struct Project {
    tests: Rc<TestSources>,
    implementations: Option<Rc<Index>>,
    listeners: Option<Rc<Listeners>>,
}

impl Indexes for Project {
    fn implementations(&mut self, types: &mut Types) -> Rc<Index> {
        let tests = Rc::clone(&self.tests);
        Rc::clone(
            self.implementations
                .get_or_insert_with(|| Rc::new(index(types, &tests))),
        )
    }

    fn listeners(&mut self, types: &mut Types) -> Rc<Listeners> {
        let tests = Rc::clone(&self.tests);
        Rc::clone(
            self.listeners
                .get_or_insert_with(|| Rc::new(listeners::index(types, &tests))),
        )
    }
}

/// What stays for the next question of the run.
#[derive(Default)]
pub struct State {
    project: Project,
    done: HashMap<String, Rc<Vec<Start>>>,
}

fn is_caught(function: &At) -> bool {
    let Some(call) = function.parent().filter(|parent| parent.is(k::CALL_EXPRESSION)) else {
        return false;
    };
    call.child("expression")
        .and_then(|access| access.child("name")?.text())
        .as_deref()
        == Some("catch")
}

/// The calls a function makes while it runs.
fn calls_of(function: &At) -> Vec<At> {
    let mut found = Vec::new();
    let mut pending: Vec<At> = function.child("body").into_iter().collect();
    while let Some(node) = pending.pop() {
        let later = is_function_like(node.kind()) && (!runs_with_caller(&node) || is_caught(&node));
        if later || is_class_like(node.kind()) || node.is(k::CATCH_CLAUSE) {
            continue;
        }
        if matches!(node.kind(), k::CALL_EXPRESSION | k::NEW_EXPRESSION) {
            found.push(node.clone());
        }
        pending.extend(node.children().into_iter().rev());
    }
    found
}

fn add(found: &mut Vec<Start>, start: Start) {
    let known = found
        .iter()
        .any(|each| each.via == start.via && each.site == start.site);
    if !known && found.iter().filter(|each| each.waited == start.waited).count() < MOST {
        found.push(start);
    }
}

fn inherited(label: &str, targets: &[&[Start]]) -> Vec<Start> {
    let Some((first, others)) = targets.split_first() else {
        return Vec::new();
    };
    let shared = first.iter().filter(|start| {
        others
            .iter()
            .all(|other| other.iter().any(|each| each.via == start.via))
    });
    shared
        .map(|start| {
            let path = std::iter::once(label.to_string())
                .chain(start.path.iter().cloned())
                .collect();
            Start { path, ..start.clone() }
        })
        .collect()
}

impl State {
    pub fn tests_from(&mut self, tests: Option<&Rc<TestSources>>) {
        if let Some(tests) = tests
            && self.project.implementations.is_none()
        {
            self.project.tests = Rc::clone(tests);
        }
    }

    fn node(&mut self, types: &mut Types, function: &At) -> (Node, Vec<At>) {
        let mut node = Node {
            direct: Vec::new(),
            edges: Vec::new(),
        };
        let mut reached = Vec::new();
        for call in calls_of(function) {
            let Effect { direct, edges } = effect(types, &mut self.project, &call);
            node.direct.extend(direct);
            for edge in edges {
                node.edges
                    .push((edge.label, edge.targets.iter().map(At::handle).collect()));
                reached.extend(edge.targets);
            }
        }
        (node, reached)
    }

    fn solve(&mut self, types: &mut Types, roots: Vec<At>) {
        let mut nodes: HashMap<String, Node> = HashMap::new();
        let mut order = Vec::new();
        let mut pending = roots;
        while let Some(function) = pending.pop() {
            let key = function.handle();
            if self.done.contains_key(&key) || nodes.contains_key(&key) {
                continue;
            }
            let (node, reached) = self.node(types, &function);
            pending.extend(reached);
            order.push(key.clone());
            nodes.insert(key, node);
        }
        let mut found: HashMap<String, Vec<Start>> = HashMap::new();
        let mut changed = true;
        while changed {
            changed = false;
            for key in order.iter().rev() {
                let node = &nodes[key];
                let mut starts = found.get(key).cloned().unwrap_or_default();
                let before = starts.len();
                node.direct.iter().for_each(|start| add(&mut starts, start.clone()));
                for (label, targets) in &node.edges {
                    let known: Vec<&[Start]> = targets
                        .iter()
                        .map(|target| match self.done.get(target) {
                            Some(done) => done.as_slice(),
                            None => found.get(target).map(Vec::as_slice).unwrap_or_default(),
                        })
                        .collect();
                    inherited(label, &known)
                        .into_iter()
                        .for_each(|start| add(&mut starts, start));
                }
                if starts.len() != before {
                    changed = true;
                    found.insert(key.clone(), starts);
                }
            }
        }
        for key in order {
            let starts = found.remove(&key).unwrap_or_default();
            self.done.insert(key, Rc::new(starts));
        }
    }

    pub fn function(&mut self, types: &mut Types, function: &At) -> Rc<Vec<Start>> {
        self.solve(types, vec![function.clone()]);
        self.done.get(&function.handle()).cloned().unwrap_or_default()
    }

    pub fn call(&mut self, types: &mut Types, call: &At) -> Vec<Start> {
        let Effect { direct, edges } = effect(types, &mut self.project, call);
        let mut found = Vec::new();
        direct.into_iter().for_each(|start| add(&mut found, start));
        for edge in edges {
            let summaries: Vec<Rc<Vec<Start>>> =
                edge.targets.iter().map(|target| self.function(types, target)).collect();
            let known: Vec<&[Start]> = summaries.iter().map(|summary| summary.as_slice()).collect();
            inherited(&edge.label, &known)
                .into_iter()
                .for_each(|start| add(&mut found, start));
        }
        found
    }
}
