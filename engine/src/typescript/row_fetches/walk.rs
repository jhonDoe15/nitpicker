//! A component or hook read statement by statement: what its names hold, and what makes it fetch for a row.
use super::fetch::{is_query_hook, requested, sent_by_project};
use super::find::{Body, Callable, Module, resolve};
use super::render::{few, written};
use super::value::{Bound, Env, Value, bound, eval, key_name};
use crate::typescript::rules::support::nodes::is_hook_name;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, Statement, VariableDeclarator};
use std::collections::HashMap;

const MAX_STACK: usize = 8;
const MAX_VISITS: usize = 3000;

/// The fetch a row leads to, and the element of the list's file that leads there.
#[derive(Clone)]
pub struct Hit {
    pub path: String,
    pub hook: String,
    pub component: String,
    pub row: String,
    pub at: u32,
    /// Seen to send a request to the project's server.
    pub sent: bool,
}

/// A list whose rows fetch, found in the file under check.
pub struct Site {
    pub list: String,
    pub hit: Hit,
}

#[derive(Default)]
pub struct Walk {
    pub sites: Vec<Site>,
    /// The file under check, the only one whose lists are reported.
    pub root: String,
    /// Some file on the way fills the query cache or batches lookups.
    pub batched: bool,
    /// Too many components were read to say anything about the file.
    pub exhausted: bool,
    visits: usize,
    /// How often a walk was cut short by the depth limit or by a component inside itself.
    cuts: usize,
    known: HashMap<String, (Option<Hit>, bool)>,
    stack: Vec<(String, String)>,
}

/// One function being read. A `row` frame runs once for each entry of a list; the others only hold lists.
pub struct Frame<'m, 'b, 'a> {
    pub module: Module<'b, 'a>,
    pub owner: &'m str,
    pub env: Env,
    pub row: bool,
    /// An earlier `return` depends on something outside the row, so what follows may never render.
    pub guarded: bool,
    pub hit: Option<Hit>,
}

impl<'m, 'b, 'a> Frame<'m, 'b, 'a> {
    pub fn new(module: Module<'b, 'a>, owner: &'m str, env: Env, row: bool) -> Self {
        Frame {
            module,
            owner,
            env,
            row,
            guarded: false,
            hit: None,
        }
    }

    pub fn found(&mut self, hit: Option<Hit>) {
        if self
            .hit
            .as_ref()
            .is_none_or(|known| !known.sent && hit.as_ref().is_some_and(|hit| hit.sent))
        {
            self.hit = hit;
        }
    }
}

fn bind(env: &mut Env, pattern: &BindingPattern, bound: Bound) {
    match pattern {
        BindingPattern::BindingIdentifier(name) => {
            env.insert(name.name.to_string(), bound);
        }
        BindingPattern::AssignmentPattern(assignment) => bind(env, &assignment.left, bound),
        BindingPattern::ObjectPattern(object) => {
            let mut taken = Vec::new();
            for property in &object.properties {
                let name = key_name(&property.key).unwrap_or_default().to_string();
                bind(env, &property.value, Bound::One(bound.member(&name)));
                taken.push(name);
            }
            if let Some(rest) = &object.rest {
                let left = match &bound {
                    Bound::Record(fields, other) => {
                        let mut fields = fields.clone();
                        fields.retain(|name, _| !taken.iter().any(|taken| taken == name));
                        Bound::Record(fields, other.clone())
                    }
                    whole @ Bound::One(_) => whole.clone(),
                };
                bind(env, &rest.argument, left);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for (index, element) in array.elements.iter().enumerate() {
                if let Some(element) = element {
                    bind(env, element, Bound::One(bound.member(&index.to_string())));
                }
            }
        }
    }
}

pub fn bind_parameters(env: &mut Env, callable: Callable, given: &[Bound]) {
    for (index, parameter) in callable.params.items.iter().enumerate() {
        let bound = given.get(index).cloned().unwrap_or(Bound::One(Value::default()));
        bind(env, &parameter.pattern, bound);
    }
}

impl Walk {
    pub fn of(root: &str) -> Self {
        Walk {
            root: root.to_string(),
            ..Walk::default()
        }
    }

    pub fn body(&mut self, frame: &mut Frame, body: Body) {
        match body {
            Body::Block(block) => self.statements(frame, &block.statements),
            Body::Expression(expression) => self.expression(frame, expression),
        }
    }

    pub fn statements(&mut self, frame: &mut Frame, statements: &[Statement]) {
        for statement in statements {
            self.statement(frame, statement);
        }
    }

    fn statement(&mut self, frame: &mut Frame, statement: &Statement) {
        match statement {
            Statement::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    self.declarator(frame, declarator);
                }
            }
            Statement::ExpressionStatement(found) => self.expression(frame, &found.expression),
            Statement::ReturnStatement(found) => {
                if let Some(argument) = &found.argument {
                    self.expression(frame, argument);
                }
            }
            Statement::BlockStatement(block) => self.statements(frame, &block.body),
            Statement::IfStatement(branch) => {
                let outside = eval(&frame.env, &branch.test).other;
                let before = frame.guarded;
                frame.guarded = before || frame.row && outside;
                self.statement(frame, &branch.consequent);
                if let Some(alternate) = &branch.alternate {
                    self.statement(frame, alternate);
                }
                let leaves = returns(&branch.consequent) || branch.alternate.as_ref().is_some_and(returns);
                frame.guarded = before || frame.row && outside && leaves;
            }
            Statement::SwitchStatement(choice) => {
                let outside = eval(&frame.env, &choice.discriminant).other;
                let before = frame.guarded;
                frame.guarded = before || frame.row && outside;
                for case in &choice.cases {
                    self.statements(frame, &case.consequent);
                }
                let leaves = choice.cases.iter().any(|case| case.consequent.iter().any(returns));
                frame.guarded = before || frame.row && outside && leaves;
            }
            _ => {}
        }
    }

    fn declarator(&mut self, frame: &mut Frame, declarator: &VariableDeclarator) {
        let Some(init) = &declarator.init else { return };
        let bound = match init.get_inner_expression() {
            Expression::CallExpression(call) => {
                if let Some(fetches) = self.hook(frame, call) {
                    Bound::One(if fetches { Value::data() } else { Value::other() })
                } else {
                    self.expression(frame, init);
                    let mut value = memoized(&frame.env, call).unwrap_or_else(|| eval(&frame.env, init));
                    value.short = few(frame.module, init);
                    Bound::One(value)
                }
            }
            Expression::ArrayExpression(array) if written(array) => {
                self.expression(frame, init);
                Bound::One(Value::default())
            }
            _ => {
                self.expression(frame, init);
                match bound(&frame.env, init) {
                    Bound::One(mut value) => {
                        value.short = value.short || few(frame.module, init);
                        Bound::One(value)
                    }
                    record @ Bound::Record(..) => record,
                }
            }
        };
        bind(&mut frame.env, &declarator.id, bound);
    }

    /// When the call is a hook other than `useMemo`: whether it fetches. A row's frame keeps the fetch it finds.
    pub fn hook(&mut self, frame: &mut Frame, call: &CallExpression) -> Option<bool> {
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return None;
        };
        let name = callee.name.as_str();
        if !is_hook_name(name) || name == "useMemo" {
            return None;
        }
        if is_query_hook(frame.module, name) {
            if let Some((path, sent)) = requested(frame.module, &frame.env, call).filter(|_| frame.row) {
                let owner = frame.owner.to_string();
                let hit = Hit {
                    path,
                    sent,
                    hook: name.to_string(),
                    component: owner,
                    row: String::new(),
                    at: 0,
                };
                frame.found(Some(hit));
            }
            return Some(true);
        }
        let given: Vec<Bound> = call
            .arguments
            .iter()
            .map(|each| each.as_expression().map(|each| bound(&frame.env, each)))
            .map(|each| each.unwrap_or_else(|| Bound::One(Value::other())))
            .collect();
        let (mut hit, data) = self.function(frame.module, name, &given, frame.row);
        if let Some(hit) = hit.as_mut().filter(|hit| !hit.sent) {
            let written: Vec<&Expression> = call.arguments.iter().filter_map(Argument::as_expression).collect();
            hit.sent = sent_by_project(frame.module, &written);
        }
        let fetches = data || hit.is_some();
        frame.found(hit.map(|hit| Hit {
            component: frame.owner.to_string(),
            hook: name.to_string(),
            ..hit
        }));
        Some(fetches)
    }

    /// Reads the function `name` stands for with these arguments: the fetch it makes for a row, and whether it
    /// queries at all.
    pub fn function(&mut self, module: Module, name: &str, given: &[Bound], row: bool) -> (Option<Hit>, bool) {
        let mut answer = (None, false);
        let batched = resolve(module, name, &mut |found, callable| {
            let key = (found.path.to_string(), name.to_string());
            let asked = format!("{key:?}{row}{given:?}");
            if let Some(known) = self.known.get(&asked) {
                answer = known.clone();
                return;
            }
            if self.stack.len() >= MAX_STACK || self.stack.contains(&key) {
                self.cuts += 1;
                return;
            }
            self.visits += 1;
            if self.visits > MAX_VISITS {
                self.exhausted = true;
                return;
            }
            let cuts = self.cuts;
            self.stack.push(key);
            let mut env = HashMap::new();
            bind_parameters(&mut env, callable, given);
            let mut inner = Frame::new(found, name, env, row);
            self.body(&mut inner, callable.body);
            self.stack.pop();
            let data = inner.env.values().any(|bound| bound.value().data);
            answer = (inner.hit, data);
            if cuts == self.cuts {
                self.known.insert(asked, answer.clone());
            }
        });
        self.batched = self.batched || batched;
        answer
    }
}

pub fn returns(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(returns),
        Statement::IfStatement(branch) => returns(&branch.consequent) || branch.alternate.as_ref().is_some_and(returns),
        _ => false,
    }
}

/// What a `useMemo` callback that is one expression holds.
fn memoized(env: &Env, call: &CallExpression) -> Option<Value> {
    let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
        return None;
    };
    if callee.name != "useMemo" {
        return None;
    }
    let Expression::ArrowFunctionExpression(arrow) = call.arguments.first()?.as_expression()? else {
        return None;
    };
    Some(
        arrow
            .get_expression()
            .map_or_else(Value::other, |expression| match expression.get_inner_expression() {
                Expression::ArrayExpression(array) if written(array) => Value::default(),
                other => eval(env, other),
            }),
    )
}
