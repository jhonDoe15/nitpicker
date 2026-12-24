//! Runs the functions of a project on values that stand for rows and numbers, in the order of their statements.
pub(super) mod access;
mod calls;
mod expressions;
mod scopes;
mod sums;

use super::judge::Finding;
use super::project::Project;
use super::value::rows::{Held, Row, Transaction};
use super::value::{Closure, Value};
use crate::typescript::syntax::{Pattern, Stmt};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

const MAX_DEPTH: usize = 6;
const MAX_STEPS: usize = 200_000;

pub struct Machine<'p> {
    pub project: &'p Project,
    pub file: usize,
    pub scopes: Vec<HashMap<String, Value>>,
    pub this: Value,
    pub rows: Vec<Row>,
    pub transactions: Vec<Transaction>,
    pub held: Vec<Held>,
    /// The transaction that libraries which find it by themselves are in.
    pub ambient: Option<usize>,
    pub ambient_libraries: HashSet<super::value::Library>,
    /// How many locks of the code itself are around this statement.
    pub locked: u32,
    pub claimed: Vec<Held>,
    /// The row of `req.user`, which every mention stands for.
    pub user: Option<usize>,
    /// The transaction that each connection or session has open.
    pub open: HashMap<usize, usize>,
    pub connections: usize,
    /// Where a method of an entity was called, which is where its changes are reported.
    pub site: Option<(usize, u32)>,
    pub root: usize,
    pub returns: Vec<Value>,
    pub findings: BTreeMap<(usize, u32), Finding>,
    /// The sums that a function gives back to its caller.
    pub handed_out: HashSet<usize>,
    /// The functions that another function called.
    pub called: HashSet<usize>,
    modules: HashMap<(usize, String), Value>,
    depth: usize,
    steps: usize,
}

pub fn identity<T>(shared: &T) -> usize {
    std::ptr::from_ref(shared).cast::<u8>() as usize
}

impl<'p> Machine<'p> {
    pub fn new(project: &'p Project) -> Machine<'p> {
        Machine {
            project,
            file: 0,
            scopes: Vec::new(),
            this: Value::Unknown,
            rows: Vec::new(),
            transactions: Vec::new(),
            held: Vec::new(),
            ambient: None,
            ambient_libraries: HashSet::new(),
            locked: 0,
            claimed: Vec::new(),
            user: None,
            open: HashMap::new(),
            connections: 0,
            site: None,
            root: 0,
            returns: Vec::new(),
            findings: BTreeMap::new(),
            handed_out: HashSet::new(),
            called: HashSet::new(),
            modules: HashMap::new(),
            depth: 0,
            steps: 0,
        }
    }

    /// Forgets what one root did, so that the next starts from nothing.
    pub fn reset(&mut self, file: usize) {
        self.file = file;
        self.scopes = vec![HashMap::new()];
        self.this = Value::Unknown;
        self.rows.clear();
        self.transactions.clear();
        self.held.clear();
        self.claimed.clear();
        self.user = None;
        self.open.clear();
        self.site = None;
        self.ambient = None;
        self.locked = 0;
        self.returns.clear();
        self.depth = 0;
        self.steps = 0;
    }

    pub fn block(&mut self, statements: &[Stmt]) {
        statements.iter().for_each(|statement| self.statement(statement));
    }

    fn scoped(&mut self, statements: &[Stmt]) {
        self.scopes.push(HashMap::new());
        self.block(statements);
        self.scopes.pop();
    }

    fn statement(&mut self, statement: &Stmt) {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return;
        }
        match statement {
            Stmt::Let(pattern, value) => {
                let value = value.as_ref().map(|value| self.eval(value)).unwrap_or_default();
                self.bind(pattern, value);
            }
            Stmt::Expr(node) => {
                let value = self.eval(node);
                self.settle(value);
            }
            Stmt::Return(node) => {
                if let Some(node) = node {
                    let value = self.eval(node);
                    let value = self.settle(value);
                    self.hand_out(&value, 0);
                    self.returns.push(value);
                }
            }
            Stmt::If(test, then, other) => {
                self.eval(test);
                self.scoped(then);
                self.scoped(other);
            }
            Stmt::Block(statements) => self.scoped(statements),
            Stmt::Loop(pattern, over, body) => {
                let element = over.as_ref().map(|over| {
                    let value = self.eval(over);
                    let value = self.settle(value);
                    self.element(&value)
                });
                self.scopes.push(HashMap::new());
                if let Some(pattern) = pattern {
                    self.bind(pattern, element.unwrap_or_default());
                }
                self.block(body);
                self.scopes.pop();
            }
            Stmt::Function(name, function) => {
                let closure = if self.root == 0 && self.scopes.len() == 1 {
                    Value::Function(Rc::new(Closure {
                        file: self.file,
                        function: function.clone(),
                        scopes: Vec::new(),
                        this: Value::Unknown,
                    }))
                } else {
                    self.closure(function.clone())
                };
                self.bind(&Pattern::Name(name.clone()), closure);
            }
            Stmt::Class(class) => {
                let value = Value::Class(self.file, class.clone());
                self.bind(&Pattern::Name(class.name.clone()), value);
            }
        }
    }

    fn hand_out(&mut self, value: &Value, depth: usize) {
        if depth > 3 {
            return;
        }
        match value {
            Value::Derived(derived) => {
                self.handed_out
                    .extend(derived.parts.iter().map(|part| identity(&**part)));
            }
            Value::Sql(_, values) | Value::List(values) => {
                values.iter().for_each(|value| self.hand_out(value, depth + 1))
            }
            Value::Object(items) => items.iter().for_each(|item| self.hand_out(&item.value, depth + 1)),
            _ => {}
        }
    }

    pub fn closure(&mut self, function: Arc<crate::typescript::syntax::Function>) -> Value {
        Value::Function(Rc::new(Closure {
            file: self.file,
            function,
            scopes: self.scopes.clone(),
            this: self.this.clone(),
        }))
    }

    /// Calls a function of the project with these arguments. A walk that ran out of steps saw only a part of the
    /// function, which is then still walked on its own.
    pub fn invoke(&mut self, closure: &Closure, arguments: Vec<Value>) -> Value {
        let function = &closure.function;
        if self.depth >= MAX_DEPTH || self.steps > MAX_STEPS {
            return Value::Unknown;
        }
        let saved_scopes = std::mem::replace(&mut self.scopes, closure.scopes.clone());
        let saved_this = std::mem::replace(&mut self.this, closure.this.clone());
        let saved_file = std::mem::replace(&mut self.file, closure.file);
        let saved_returns = std::mem::take(&mut self.returns);
        let id = identity(&**function);
        let saved_locked = self.locked;
        self.depth += 1;
        self.scopes.push(HashMap::new());
        let arguments: Vec<Value> = arguments.into_iter().map(|value| self.kept(value)).collect();
        let mut arguments = arguments.into_iter();
        for param in &function.params {
            let value = arguments.next().unwrap_or_default();
            self.bind(&param.pattern, value);
        }
        let saved = self.decorated(&function.decorators);
        self.block(&function.body);
        self.undecorate(saved);
        if id != self.root && self.steps <= MAX_STEPS {
            self.called.insert(id);
        }
        self.locked = saved_locked;
        self.depth -= 1;
        let returns = std::mem::replace(&mut self.returns, saved_returns);
        self.scopes = saved_scopes;
        self.this = saved_this;
        self.file = saved_file;
        returns
            .into_iter()
            .fold(Value::Unknown, |found, next| self.either(found, next))
    }
}
