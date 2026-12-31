mod calls;
mod expressions;
mod helpers;
mod queries;
mod taint;

use super::report::Findings;
use super::things::{Callable, Client, Env, World};
use oxc_ast::ast::{ArrowFunctionBody, Expression, ForStatementInit, Statement};
use oxc_semantic::SymbolId;
use oxc_span::Span;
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

pub struct Walk<'w, 'p, 'a, 's> {
    world: &'w mut World<'p, 'a>,
    shared: &'w mut Shared,
    sink: Sink<'s>,
    client: Rc<Client>,
    handle: Option<String>,
    module: usize,
    env: Env<'a>,
    taint: Taint,
    body: Span,
    start: Option<u32>,
    active: bool,
    in_catch: bool,
    survives: bool,
    written: HashSet<String>,
    inlined: Vec<SymbolId>,
}

fn span_of(function: Callable) -> Span {
    match function {
        Callable::Function(function) => function.span,
        Callable::Arrow(arrow) => arrow.span,
    }
}

pub fn report<'a>(world: &mut World<'_, 'a>, transaction: Transaction<'a>, file: &str, findings: &mut Findings) {
    let mut shared = Shared::default();
    let relative = match world.relative(transaction.module) {
        other if other == file => file.to_string(),
        other => other,
    };
    let body = span_of(transaction.function);
    let taint = Taint::of(world, transaction.module, body, &transaction.handles);
    let mut walk = Walk {
        world,
        shared: &mut shared,
        sink: Sink::Report {
            file: &relative,
            findings,
        },
        client: transaction.client,
        handle: transaction.handle,
        module: transaction.module,
        env: Env::new(),
        taint,
        body,
        start: transaction.start,
        active: transaction.start.is_none(),
        in_catch: false,
        survives: false,
        written: HashSet::new(),
        inlined: Vec::new(),
    };
    walk.function(transaction.function, true);
}

fn gives_up(statement: &Statement, text: &str) -> bool {
    match statement {
        Statement::ThrowStatement(_) => true,
        Statement::ExpressionStatement(found) => {
            let span = found.span;
            let written = &text[span.start as usize..span.end as usize];
            written.contains(".rollback(") || written.contains(".rollbackTransaction(")
        }
        _ => false,
    }
}

impl<'a> Walk<'_, '_, 'a, '_> {
    fn function(&mut self, function: Callable<'a>, returns_run: bool) {
        match function {
            Callable::Function(function) => {
                if let Some(body) = &function.body {
                    self.statements(&body.statements);
                }
            }
            Callable::Arrow(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => self.statements(&body.statements),
                other => {
                    if let Some(value) = other.as_expression() {
                        self.expression(value, returns_run);
                    }
                }
            },
        }
    }

    fn statements(&mut self, list: &'a [Statement<'a>]) {
        let text = self.world.module(self.module).text;
        for (index, statement) in list.iter().enumerate() {
            let outer = self.survives;
            self.survives = list[index + 1..].iter().any(|later| gives_up(later, text));
            self.statement(statement);
            self.survives = outer;
        }
    }

    fn branch(&mut self, statement: &'a Statement<'a>) {
        let active = self.active;
        match statement {
            Statement::BlockStatement(block) => self.statements(&block.body),
            other => self.statement(other),
        }
        self.active = active;
    }

    fn excluded(&mut self, list: &'a [Statement<'a>], catches: bool) {
        let (active, in_catch) = (self.active, self.in_catch);
        self.in_catch |= catches;
        self.active &= self.start.is_none();
        self.statements(list);
        (self.active, self.in_catch) = (active, in_catch);
    }

    fn value(&mut self, expression: Option<&'a Expression<'a>>, runs: bool) {
        if let Some(expression) = expression {
            self.expression(expression, runs);
        }
    }

    fn ends(&mut self, span: Span) {
        let (Some(_), Some(handle)) = (self.start, &self.handle) else {
            return;
        };
        let text = self.world.module(self.module).text;
        let written = &text[span.start as usize..span.end as usize];
        let ends = [".commit(", ".rollback(", ".commitTransaction(", ".rollbackTransaction("];
        if written.contains(handle.as_str()) && ends.iter().any(|end| written.contains(end)) {
            self.active = false;
        }
    }

    fn statement(&mut self, statement: &'a Statement<'a>) {
        match statement {
            Statement::ExpressionStatement(found) => {
                self.expression(&found.expression, false);
                self.ends(found.span);
            }
            Statement::VariableDeclaration(found) => {
                for declarator in &found.declarations {
                    self.value(declarator.init.as_ref(), false);
                }
                self.ends(found.span);
            }
            Statement::ReturnStatement(found) => {
                self.value(found.argument.as_ref(), true);
                self.ends(found.span);
            }
            Statement::ThrowStatement(found) => self.expression(&found.argument, false),
            Statement::IfStatement(found) => {
                self.expression(&found.test, false);
                self.branch(&found.consequent);
                if let Some(other) = &found.alternate {
                    self.branch(other);
                }
            }
            Statement::ForOfStatement(found) => {
                self.expression(&found.right, found.r#await);
                self.branch(&found.body);
            }
            Statement::ForInStatement(found) => self.branch(&found.body),
            Statement::ForStatement(found) => {
                if let Some(ForStatementInit::VariableDeclaration(init)) = &found.init {
                    for declarator in &init.declarations {
                        self.value(declarator.init.as_ref(), false);
                    }
                }
                self.value(found.test.as_ref(), false);
                self.branch(&found.body);
            }
            Statement::WhileStatement(found) => {
                self.expression(&found.test, false);
                self.branch(&found.body);
            }
            Statement::DoWhileStatement(found) => {
                self.branch(&found.body);
                self.expression(&found.test, false);
            }
            Statement::SwitchStatement(found) => {
                self.expression(&found.discriminant, false);
                for case in &found.cases {
                    let active = self.active;
                    self.statements(&case.consequent);
                    self.active = active;
                }
            }
            Statement::BlockStatement(found) => self.statements(&found.body),
            Statement::TryStatement(found) => {
                self.statements(&found.block.body);
                if let Some(handler) = &found.handler {
                    self.excluded(&handler.body.body, true);
                }
                if let Some(finalizer) = &found.finalizer {
                    self.excluded(&finalizer.body, false);
                }
            }
            Statement::LabeledStatement(found) => self.statement(&found.body),
            _ => {}
        }
    }

    fn step(&mut self) -> bool {
        self.shared.steps += 1;
        self.shared.steps < MAX_STEPS
    }
}
