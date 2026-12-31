mod calls;
mod expressions;
mod helpers;
mod queries;
mod statements;
mod taint;

use super::report::Findings;
use super::things::{Callable, Client, Env, World};
use crate::stated::facts::{is_generated, is_test};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use taint::Taint;

const MAX_STEPS: usize = 200_000;

pub struct Transaction<'a> {
    pub client: Rc<Client>,
    pub handle: Option<String>,
    pub handles: Vec<SymbolId>,
    pub module: usize,
    pub function: Callable<'a>,
    pub start: Option<u32>,
}

#[derive(Clone)]
pub struct Effect {
    pub writes: bool,
    pub table: String,
    pub exempt: bool,
    pub module: usize,
    pub at: u32,
}

#[derive(Default)]
pub struct Shared {
    pub memo: HashMap<String, Rc<Vec<Effect>>>,
    pub stack: Vec<(usize, u32)>,
    pub steps: usize,
}

pub enum Sink<'s> {
    Report { file: &'s str, findings: &'s mut Findings },
    Collect(Vec<Effect>),
}

struct Scope<'a> {
    client: Rc<Client>,
    module: usize,
    taint: Taint<'a>,
    body: Span,
}

pub struct Walk<'w, 'p, 'a, 's> {
    world: &'w mut World<'p, 'a>,
    shared: &'w mut Shared,
    sink: Sink<'s>,
    client: Rc<Client>,
    handle: Option<String>,
    module: usize,
    env: Env<'a>,
    taint: Taint<'a>,
    body: Span,
    start: Option<u32>,
    active: bool,
    in_catch: bool,
    survives: bool,
    written: HashSet<String>,
    inlined: HashSet<(SymbolId, [bool; 4], String)>,
    ends: Option<Regex>,
}

fn ending(handle: &str) -> Option<Regex> {
    let calls = "commit|rollback|commitTransaction|rollbackTransaction";
    Regex::new(&format!(
        r"(?:^|[^\w$.]){}\s*\??\.\s*(?:{calls})\s*\(",
        regex::escape(handle)
    ))
    .ok()
}

impl<'w, 'p, 'a, 's> Walk<'w, 'p, 'a, 's> {
    fn new(world: &'w mut World<'p, 'a>, shared: &'w mut Shared, scope: Scope<'a>) -> Self {
        Walk {
            world,
            shared,
            sink: Sink::Collect(Vec::new()),
            client: scope.client,
            handle: None,
            module: scope.module,
            env: Env::new(),
            taint: scope.taint,
            body: scope.body,
            start: None,
            active: true,
            in_catch: false,
            survives: false,
            written: HashSet::new(),
            inlined: HashSet::new(),
            ends: None,
        }
    }

    fn forgiven(&self) -> bool {
        self.in_catch || self.survives
    }

    fn written_at(&self, span: Span) -> &'a str {
        let text = self.world.module(self.module).text;
        text.get(span.start as usize..span.end as usize).unwrap_or_default()
    }

    fn name_at(&self, span: Span) -> String {
        self.written_at(span).split_whitespace().collect()
    }

    fn step(&mut self) -> bool {
        self.shared.steps += 1;
        self.shared.steps < MAX_STEPS
    }
}

pub fn report<'a>(world: &mut World<'_, 'a>, transaction: Transaction<'a>, (file, findings): (&str, &mut Findings)) {
    let mut shared = Shared::default();
    let relative = world.relative(transaction.module);
    if relative != file && (is_test(&relative) || is_generated(world.module(transaction.module).text)) {
        return;
    }
    let ends = transaction.start.and(transaction.handle.as_deref()).and_then(ending);
    let body = transaction.function.span();
    let taint = Taint::of(world, (transaction.module, body), &transaction.handles);
    let scope = Scope {
        client: transaction.client,
        module: transaction.module,
        taint,
        body,
    };
    let mut walk = Walk::new(world, &mut shared, scope);
    walk.sink = Sink::Report {
        file: &relative,
        findings,
    };
    walk.handle = transaction.handle;
    walk.start = transaction.start;
    walk.active = transaction.start.is_none();
    walk.ends = ends;
    walk.function(transaction.function, true);
}
