mod branches;
mod loops;
mod methods;
mod names;
pub mod state;
mod steps;
pub mod values;

use super::calls::Called;
use crate::rust::rules::support::{View, callee};
use state::{Event, State};
use std::collections::HashMap;
use std::rc::Rc;
use values::{OTHER, Value, What};

#[derive(Clone, Copy, Debug)]
pub enum Start {
    Fails,
    IsEmpty,
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub node: u32,
    pub start: Start,
}

pub struct Calls<'a, 'f> {
    pub view: &'a View<'f>,
    pub known: HashMap<u32, Rc<Called>>,
}

impl Calls<'_, '_> {
    pub fn at(&self, node: u32) -> Option<Rc<Called>> {
        self.known.get(&node).cloned()
    }

    pub fn inside(&self, region: u32) -> Vec<(u32, Rc<Called>)> {
        let mut found: Vec<(u32, Rc<Called>)> = match self.view.below(region) {
            all if all.clone().count() < self.known.len() => {
                all.filter_map(|node| Some((node, self.at(node)?))).collect()
            }
            all => {
                let own = self.known.iter().filter(|(node, _)| all.contains(node));
                own.map(|(at, one)| (*at, one.clone())).collect()
            }
        };
        found.sort_by_key(|(node, _)| *node);
        found
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub dropped_at: Option<usize>,
    pub is_certain: bool,
    pub is_logged: bool,
    pub is_kept: bool,
    pub is_endless: bool,
    pub hands_on: bool,
    pub paths: Vec<Vec<Event>>,
}

pub struct Walk<'a, 'f> {
    pub view: &'a View<'f>,
    pub calls: &'a Calls<'a, 'f>,
    pub function: u32,
    pub site: Site,
    pub state: State,
    pub outcome: Outcome,
    pub steps: usize,
    loops: Vec<Option<State>>,
    closures: Vec<Option<State>>,
}

const MOST_STEPS: usize = 40_000;
const COPIED_IN_A_STEP: usize = 8;

impl<'a, 'f> Walk<'a, 'f> {
    pub fn of(calls: &'a Calls<'a, 'f>, function: u32, site: Site) -> Walk<'a, 'f> {
        Walk {
            view: calls.view,
            calls,
            function,
            site,
            state: State::default(),
            outcome: Outcome::default(),
            steps: 0,
            loops: Vec::new(),
            closures: Vec::new(),
        }
    }

    pub fn run(mut self) -> (Outcome, usize) {
        if let Some(body) = self.view.field(self.function, "body") {
            self.answer(body);
        }
        (self.outcome, self.steps)
    }

    pub fn copied(&mut self) -> State {
        self.steps += self.state.size() / COPIED_IN_A_STEP;
        self.state.clone()
    }

    pub fn start_of(&self, node: u32) -> usize {
        self.view.nodes[node as usize].start
    }

    pub fn keeps(&mut self) {
        self.outcome.is_kept = true;
        self.state.is_over = true;
    }

    pub fn drops(&mut self, node: u32, is_certain: bool) {
        self.outcome.is_certain |= is_certain;
        if self.outcome.dropped_at.is_none() {
            self.outcome.dropped_at = Some(self.start_of(node));
        }
    }

    pub fn ends(&mut self, answer: Option<u32>, value: Value) {
        if value.what == What::Reason && self.state.is_hit {
            self.keeps();
            return;
        }
        if !self.closures.is_empty() {
            if !value.is(What::Failed) && value.what != What::Raised {
                let state = self.copied();
                let Some(frame) = self.closures.last_mut() else { return };
                *frame = Some(
                    frame
                        .take()
                        .map_or_else(|| state.clone(), |held| held.joined(state.clone())),
                );
            }
            self.state.is_over = true;
            return;
        }
        self.state.is_over = true;
        if !self.state.is_hit || value.is(What::Failed) {
            return;
        }
        self.outcome.hands_on |= value.what == What::Empty && (value.due || self.state.because.is_some());
        if let Some(node) = answer.filter(|_| value.what != What::Raised) {
            let node = self.unwrapped(node);
            self.state.events.push(Event::Claimed {
                node,
                because: self.state.because,
            });
        }
        let events = std::mem::take(&mut self.state.events);
        self.outcome.paths.push(events);
    }

    fn unwrapped(&self, node: u32) -> u32 {
        match self.view.kind(node) {
            "expression_statement" | "return_expression" => self
                .view
                .children(node)
                .last()
                .map_or(node, |inner| self.unwrapped(*inner)),
            _ => node,
        }
    }

    pub fn contains_site(&self, node: u32) -> bool {
        self.view.below(node).contains(&self.site.node)
    }

    pub fn eval(&mut self, node: u32) -> Value {
        if self.state.is_over {
            return OTHER;
        }
        self.steps += 1;
        if self.steps > MOST_STEPS {
            self.keeps();
            return OTHER;
        }
        if !self.state.is_hit && !self.contains_site(node) {
            return self.before(node);
        }
        self.step(node)
    }

    fn before(&mut self, node: u32) -> Value {
        match self.view.kind(node) {
            "let_declaration" => {
                let value = self
                    .view
                    .field(node, "value")
                    .map_or(OTHER, |value| self.literal(value));
                self.binds(node, value);
                OTHER
            }
            _ => {
                let value = self.literal(node);
                if value.what == What::Other {
                    self.forgets(node);
                }
                value
            }
        }
    }

    fn forgets(&mut self, region: u32) {
        for name in self.changed_in(region) {
            self.state.set(&name, OTHER);
        }
    }

    pub fn changed_in(&self, region: u32) -> Vec<String> {
        let view = self.view;
        let targets = view.below(region).filter_map(|node| match view.kind(node) {
            "assignment_expression" | "compound_assignment_expr" => view.field(node, "left"),
            "call_expression" if callee(view, node).is_some_and(|name| methods::GROWS.contains(&name)) => {
                crate::rust::rules::support::receiver(view, node)
            }
            _ => None,
        });
        targets
            .filter_map(|target| self.root(target))
            .map(str::to_string)
            .collect()
    }

    pub fn root(&self, node: u32) -> Option<&'f str> {
        let mut at = node;
        loop {
            at = match self.view.kind(at) {
                "identifier" => return Some(self.view.text(at)),
                "field_expression" => self.view.field(at, "value")?,
                "index_expression" => *self.view.children(at).first()?,
                "call_expression" => crate::rust::rules::support::receiver(self.view, at)?,
                "unary_expression" | "reference_expression" | "parenthesized_expression" | "try_expression" => {
                    *self.view.children(at).last()?
                }
                _ => return None,
            };
        }
    }
}
