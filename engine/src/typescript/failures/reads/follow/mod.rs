//! Goes through a function as it runs when one read in it fails and an empty value takes its place, and notes what
//! happens and what does not.
mod branches;
mod calls;
mod expressions;
mod lists;
mod statements;

use crate::typescript::failures::calls::Called;
use crate::typescript::failures::reads::links::Scope;
use crate::typescript::failures::reads::values::{Kind, Value};
use crate::typescript::failures::signs::claims::Known;
use crate::typescript::failures::signs::empty::Empty;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::Span;
use std::collections::{HashMap, HashSet};

/// Where the failure becomes an empty value.
#[derive(Clone, PartialEq, Debug)]
pub enum Site {
    /// The expression with this place has the empty value.
    Call(Span, Empty),
    /// The `try` statement at this place stops at the read, and its `catch` clause runs.
    Clause {
        tried: Span,
        /// The read that fails.
        read: Span,
    },
}

pub enum What<'b> {
    /// A change of each item that does not run, because there is no item.
    Skipped {
        called: Called,
        list: Span,
    },
    Ran {
        call: &'b CallExpression<'b>,
        called: Called,
        takes_place: bool,
        loses: bool,
    },
    Read {
        called: Called,
    },
    /// An answer that claims success.
    Claimed,
    /// The empty value goes to the caller.
    Returned(Empty),
}

pub struct Event<'b> {
    pub what: What<'b>,
    pub start: u32,
    /// It happens only because nothing was found.
    pub because: bool,
    /// The function has already returned. It is what would have come next.
    pub is_past: bool,
    /// It stands in a loop of its own.
    pub repeats: bool,
    /// The branches it stands in, by the statement and which way it goes.
    ways: Vec<(u32, u8)>,
}

impl Event<'_> {
    /// Both can happen in one run of the function.
    pub fn meets(&self, other: &Event) -> bool {
        self.ways
            .iter()
            .all(|(at, way)| other.ways.iter().all(|(there, taken)| there != at || taken == way))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Next,
    /// It leaves the loop or its turn.
    Left,
    Returned,
}

pub struct Run<'r, 'b> {
    scope: &'r Scope<'r, 'b>,
    nodes: &'r Nodes<'b>,
    site: &'r Site,
    known: HashMap<SymbolId, Value>,
    has_failed: bool,
    because: bool,
    is_past: bool,
    /// A member of nothing was read, so the failure shows after all.
    has_thrown: bool,
    /// The `catch` clause runs: what it gives is what stands in for the read.
    is_clause: bool,
    /// The clause is over and gave nothing, while the block gives an answer when the read works.
    is_after_clause: bool,
    /// How many callbacks are open.
    inner: usize,
    /// How many loops are open.
    loops: usize,
    ways: Vec<(u32, u8)>,
    worth: HashMap<Span, Value>,
    /// Names that count what was done.
    counted: HashSet<SymbolId>,
    pub events: Vec<Event<'b>>,
}

impl<'r, 'b> Run<'r, 'b> {
    pub fn of(scope: &'r Scope<'r, 'b>, function: NodeId, site: &'r Site) -> Vec<Event<'b>> {
        let nodes = scope.nodes;
        let mut run = Run {
            scope,
            nodes,
            site,
            known: HashMap::new(),
            has_failed: false,
            because: false,
            is_past: false,
            has_thrown: false,
            is_clause: false,
            is_after_clause: false,
            inner: 0,
            loops: 0,
            ways: Vec::new(),
            worth: HashMap::new(),
            counted: HashSet::new(),
            events: Vec::new(),
        };
        match nodes.semantic.nodes().kind(function) {
            AstKind::Function(function) => {
                if let Some(body) = &function.body {
                    let flow = run.statements(&body.statements);
                    run.falls_off(flow, body.span);
                }
            }
            AstKind::ArrowFunctionExpression(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => {
                    let flow = run.statements(&body.statements);
                    run.falls_off(flow, body.span);
                }
                body => {
                    if let Some(value) = body.as_expression() {
                        run.returns(Some(value), arrow.span.start);
                    }
                }
            },
            _ => {}
        }
        run.events
    }

    /// The function ends without an answer although it gives one when the read works.
    fn falls_off(&mut self, flow: Flow, body: Span) {
        if flow == Flow::Next && self.is_after_clause {
            self.note(What::Returned(Empty::Undefined), body.start);
        }
    }

    fn gives_answer(&self, region: Span) -> bool {
        let gives = |kind| matches!(kind, AstKind::ReturnStatement(answer) if answer.argument.is_some());
        self.nodes.within(region).any(|(_, kind)| gives(kind))
    }

    fn note(&mut self, what: What<'b>, start: u32) -> Option<usize> {
        let is_missed = matches!(what, What::Skipped { .. });
        if !self.has_failed || self.has_thrown || (self.is_past && !is_missed) {
            return None;
        }
        let (because, is_past, repeats) = (self.because, self.is_past, self.loops > 0);
        self.events.push(Event {
            what,
            start,
            because,
            is_past,
            repeats,
            ways: self.ways.clone(),
        });
        Some(self.events.len() - 1)
    }

    /// Runs a part of the code that may be left out.
    fn maybe<R>(&mut self, at: u32, way: u8, run: impl FnOnce(&mut Self) -> R) -> R {
        let (because, is_past) = (self.because, self.is_past);
        self.ways.push((at, way));
        let result = run(self);
        self.ways.pop();
        self.because = because;
        self.is_past = is_past;
        result
    }

    fn because<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
        let before = std::mem::replace(&mut self.because, true);
        let result = run(self);
        self.because = before;
        result
    }

    fn join(&mut self, before: &HashMap<SymbolId, Value>) {
        for (symbol, value) in &mut self.known {
            *value = before
                .get(symbol)
                .map_or_else(Value::unknown, |other| value.joined(other));
        }
    }

    fn is_missing_own(value: &Value) -> bool {
        value.own && value.is_missing()
    }
}

impl<'b> Known<'b> for Run<'_, 'b> {
    fn is_true(&mut self, value: &'b Expression<'b>) -> bool {
        self.value(value).kind == Kind::True
    }

    fn tells_number(&mut self, region: Span) -> bool {
        let names: Vec<SymbolId> = self.nodes.names(region).collect();
        names
            .iter()
            .any(|name| self.counted.contains(name) || self.known.get(name).is_some_and(|value| value.own))
    }
}
