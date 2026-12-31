mod builtins;
mod calls;
mod expressions;
mod members;
mod schemas;
mod statements;
mod syntax;

use statements::{Env, Journal};

use super::module::Top;
use super::modules::{Exported, Project};
use super::{Function, Place, Shape, Value};
pub use calls::segments;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use std::collections::{HashMap, HashSet};
pub use syntax::{decorator_name, function_of, parameter_name, route_path};

pub struct Call<'c, 'a> {
    pub module: usize,
    pub expression: &'a CallExpression<'a>,
    pub segments: &'c [String],
    pub receiver: Option<&'c Value<'a>>,
    pub arguments: &'c [Value<'a>],
    pub written: &'c [Option<Place>],
    /// The text of the module that calls.
    pub text: &'a str,
    /// What the called name stands for, unless it is called on a receiver.
    pub function: &'c Value<'a>,
}

/// A write of `value` to `key` of `base`, which the code writes as `object`.
pub struct Write<'c, 'a> {
    pub base: &'c Value<'a>,
    pub object: &'a str,
    pub key: &'c str,
    pub value: &'c Value<'a>,
}

pub trait Rules<'a> {
    fn call(&mut self, call: &Call<'_, 'a>) -> Option<Value<'a>>;
    fn opaque(&mut self, name: &str, arguments: &[Value<'a>]);
    fn compare(&mut self, equality: bool, left: &Value<'a>, right: &Value<'a>);
    fn read(&mut self, key: &str, from_caller: bool);
    fn limit(&mut self);
    /// What a comparison, a membership test or a negation says.
    fn decided(&mut self, _inputs: &[&Value<'a>]) -> Value<'a> {
        Value::plain()
    }
    /// A branch starts on `test`: `text` is the test, `arms` the statements it chooses from, unless it is a `?:`.
    fn condition(&mut self, _test: &Value<'a>, _text: &'a str, _arms: Option<&'a str>) {}
    /// The ends of the arms of a branch: `open`, then `close` for each arm, then `merge`.
    fn open(&mut self) {}
    fn arm(&mut self, _text: &'a str) {}
    fn close(&mut self, _exits: bool) {}
    fn merge(&mut self) {}
    fn caught(&mut self, _handler: &'a str) {}
    /// Whether a write is taken and forgotten.
    fn stored(&mut self, _write: &Write<'_, 'a>) -> bool {
        false
    }
    fn constructed(&mut self, _function: &Value<'a>, _arguments: &[Value<'a>]) {}
    /// What a call into the project answered.
    fn returned(&mut self, _call: &Call<'_, 'a>, found: Value<'a>) -> Value<'a> {
        found
    }
}

const MAX_DEPTH: usize = 24;
const MAX_STEPS: usize = 60_000;

pub struct Machine<'m, 'a, R> {
    pub project: &'m mut Project<'a>,
    pub rules: &'m mut R,
    frame: Place,
    module: usize,
    env: Env<'a>,
    journal: Journal<'a>,
    sealed: Vec<String>,
    tops: HashMap<(usize, String), Value<'a>>,
    busy: HashSet<(usize, String)>,
    overrides: HashMap<String, Value<'a>>,
    returns: Vec<Vec<Value<'a>>>,
    this: Option<Value<'a>>,
    depth: usize,
    running: Vec<(usize, u32)>,
    steps: usize,
}

impl<'m, 'a, R: Rules<'a>> Machine<'m, 'a, R> {
    pub fn new(project: &'m mut Project<'a>, rules: &'m mut R, frame: Place) -> Self {
        Machine {
            project,
            rules,
            frame,
            module: frame.0,
            env: HashMap::new(),
            journal: Vec::new(),
            sealed: Vec::new(),
            tops: HashMap::new(),
            busy: HashSet::new(),
            overrides: HashMap::new(),
            returns: Vec::new(),
            this: None,
            depth: 0,
            running: Vec::new(),
            steps: 0,
        }
    }

    pub fn evaluate_in(&mut self, module: usize, expression: &'a Expression<'a>) -> Value<'a> {
        let outer = std::mem::replace(&mut self.module, module);
        let found = self.evaluate(expression);
        self.module = outer;
        found
    }

    fn spent(&mut self) -> bool {
        let spent = self.depth >= MAX_DEPTH || self.steps >= MAX_STEPS;
        if spent {
            self.rules.limit();
        }
        spent
    }

    pub fn restrict(&mut self, path: &str) {
        self.overrides.insert(path.to_string(), Value::server());
    }

    fn written(&self, span: Span) -> Option<Place> {
        let (module, frame) = self.frame;
        (module == self.module && frame.start <= span.start && span.end <= frame.end).then_some((module, span))
    }

    fn text(&self, span: Span) -> &'a str {
        let text: &'a str = self.project.modules[self.module].text;
        &text[span.start as usize..span.end as usize]
    }

    fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.project.modules[self.module]
            .semantic
            .scoping()
            .get_reference(reference)
            .symbol_id()
    }

    fn lookup(&mut self, identifier: &IdentifierReference) -> Option<Value<'a>> {
        let symbol = self.symbol(identifier)?;
        if let Some(found) = self.env.get(&(self.module, symbol)) {
            return Some(found.clone());
        }
        let scoping = self.project.modules[self.module].semantic.scoping();
        let is_top = scoping.symbol_scope_id(symbol) == scoping.root_scope_id();
        Some(if is_top {
            self.top(self.module, &identifier.name)
        } else {
            Value::plain()
        })
    }

    pub fn top(&mut self, module: usize, name: &str) -> Value<'a> {
        let key = (module, name.to_string());
        if let Some(known) = self.tops.get(&key) {
            return known.clone();
        }
        if !self.busy.insert(key.clone()) {
            return Value::server();
        }
        let outer = std::mem::replace(&mut self.module, module);
        let this = self.this.take();
        let found = self.declared(module, name);
        self.module = outer;
        self.this = this;
        self.busy.remove(&key);
        self.tops.insert(key, found.clone());
        found
    }

    fn declared(&mut self, module: usize, name: &str) -> Value<'a> {
        let current = self.project.modules[module].clone();
        if let Some(import) = current.imports.get(name) {
            let found = self.project.exported(module, &import.source, import.name.as_deref());
            return self.exported(found);
        }
        match current.tops.get(name) {
            Some(Top::Function(function)) => Value::shaped(Shape::Function(module, Function::Declared(function), None)),
            Some(Top::Class(class)) => Value::shaped(Shape::Class(module, class)),
            Some(Top::Expression(expression)) => self.evaluate(expression),
            Some(Top::Variable(declarator)) => {
                let value = declarator
                    .init
                    .as_ref()
                    .map_or_else(Value::plain, |init| self.evaluate(init));
                match &declarator.id {
                    BindingPattern::BindingIdentifier(_) => value,
                    pattern => {
                        self.bind(pattern, value);
                        let id = pattern.get_binding_identifiers().into_iter().find(|id| id.name == name);
                        let symbol = id.and_then(|id| id.symbol_id.get());
                        symbol
                            .and_then(|symbol| self.env.get(&(module, symbol)).cloned())
                            .unwrap_or_default()
                    }
                }
            }
            None => Value::server(),
        }
    }

    pub fn exported(&mut self, found: Exported<'a>) -> Value<'a> {
        match found {
            Exported::Package(value) => value,
            Exported::Here(module, name) if name == "*" => Value::shaped(Shape::Module(module)),
            Exported::Here(module, name) => self.top(module, &name),
        }
    }

    pub fn invoke(
        &mut self,
        module: usize,
        function: Function<'a>,
        this: Option<Value<'a>>,
        arguments: &[Value<'a>],
    ) -> Value<'a> {
        let body = (module, function.span().start);
        if self.running.contains(&body) || self.spent() {
            return Value::server();
        }
        self.running.push(body);
        self.depth += 1;
        let outer = std::mem::replace(&mut self.module, module);
        let lexical = self.written(function.span()).is_some();
        let kept = match this {
            Some(this) => self.this.replace(this),
            None if lexical => self.this.clone(),
            None => self.this.take(),
        };
        let parameters = function.parameters();
        for (at, parameter) in parameters.items.iter().enumerate() {
            let value = match (arguments.get(at), &parameter.initializer) {
                (Some(value), _) => value.clone(),
                (None, Some(initializer)) => self.evaluate(initializer),
                (None, None) => Value::plain(),
            };
            self.bind(&parameter.pattern, value);
        }
        if let Some(rest) = &parameters.rest {
            let rest_of = arguments.iter().skip(parameters.items.len()).cloned();
            let element = rest_of.reduce(Value::or_element).unwrap_or_default();
            self.bind(&rest.rest.argument, Value::list(element));
        }
        let short = match function {
            Function::Arrow(arrow) => arrow.body.as_expression(),
            Function::Declared(_) => None,
        };
        let result = if let Some(body) = short {
            self.evaluate(body)
        } else {
            self.returns.push(Vec::new());
            if let Some(body) = function.body() {
                self.statements(&body.statements);
            }
            let returns = self.returns.pop().unwrap_or_default();
            returns.into_iter().reduce(Value::either).unwrap_or_default()
        };
        self.this = kept;
        self.module = outer;
        self.depth -= 1;
        self.running.pop();
        result
    }
}
