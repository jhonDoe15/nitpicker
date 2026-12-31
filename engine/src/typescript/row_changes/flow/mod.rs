//! What the expressions of a project stand for, followed through variables, imports and calls.
mod access;
mod calls;
mod names;
mod params;
mod this;

use super::models::World;
use super::project::Project;
use super::values::syntax::bare;
use super::values::{At, Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

/// The most expressions and names one run follows.
const STEPS: usize = 4_000_000;
const DEPTH: usize = 80;

const LIBRARIES: [(&str, Library); 7] = [
    ("mongoose", Library::Mongoose),
    ("@nestjs/mongoose", Library::Mongoose),
    ("@typegoose/typegoose", Library::Mongoose),
    ("sequelize", Library::Sequelize),
    ("@sequelize/core", Library::Sequelize),
    ("sequelize-typescript", Library::Sequelize),
    ("@nestjs/sequelize", Library::Sequelize),
];

pub fn library(source: &str) -> Option<Library> {
    LIBRARIES
        .iter()
        .find(|(name, _)| *name == source)
        .map(|(_, library)| *library)
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Asked {
    Expression(usize, u32, u32),
    Name(usize, SymbolId),
}

pub struct Flow<'p, 'a> {
    pub project: &'p Project<'a>,
    pub world: World,
    known: HashMap<Asked, Value>,
    active: HashSet<Asked>,
    /// How often a question came back to itself; an answer met on such a way is not kept.
    cycles: usize,
    steps: usize,
    /// Call sites, by the name called.
    calls: Option<HashMap<&'a str, Vec<At>>>,
}

impl<'p, 'a> Flow<'p, 'a> {
    pub fn new(project: &'p Project<'a>) -> Flow<'p, 'a> {
        Flow {
            project,
            world: World::default(),
            known: HashMap::new(),
            active: HashSet::new(),
            cycles: 0,
            steps: 0,
            calls: None,
        }
    }

    pub(super) fn remembered(&mut self, asked: Asked, find: impl FnOnce(&mut Self) -> Value) -> Value {
        if let Some(known) = self.known.get(&asked) {
            return known.clone();
        }
        self.steps += 1;
        if self.steps > STEPS || self.active.len() > DEPTH {
            self.cycles += 1;
            return Value::Unknown;
        }
        if !self.active.insert(asked) {
            self.cycles += 1;
            return Value::Nothing;
        }
        let before = self.cycles;
        let found = find(self);
        self.active.remove(&asked);
        if self.cycles == before || self.active.is_empty() {
            self.known.insert(asked, found.clone());
        }
        found
    }

    /// Forgets what was met while the models were not all known.
    pub fn forget(&mut self) {
        self.known.clear();
    }

    pub fn eval(&mut self, file: usize, expression: &'a Expression<'a>) -> Value {
        let expression = bare(expression);
        let span = expression.span();
        self.remembered(Asked::Expression(file, span.start, span.end), |flow| {
            flow.fresh(file, expression)
        })
    }

    /// The value of the expression at a node.
    pub fn value_of(&mut self, at: At) -> Value {
        match self.project.files[at.0].kind(at.1) {
            AstKind::CallExpression(call) => {
                let span = call.span;
                self.remembered(Asked::Expression(at.0, span.start, span.end), |flow| {
                    flow.call(at.0, call)
                })
            }
            _ => Value::Unknown,
        }
    }

    fn fresh(&mut self, file: usize, expression: &'a Expression<'a>) -> Value {
        match expression {
            Expression::NullLiteral(_) => Value::Nothing,
            Expression::Identifier(identifier) => match self.project.files[file].nodes.symbol(identifier) {
                Some(symbol) => self.name(file, symbol),
                None if identifier.name == "undefined" => Value::Nothing,
                None => Value::Unknown,
            },
            Expression::ThisExpression(this) => self.this(file, this.node_id.get()),
            Expression::AwaitExpression(wait) => self.eval(file, &wait.argument).awaited(),
            Expression::CallExpression(call) => self.call(file, call),
            Expression::NewExpression(made) => self.made(file, made),
            Expression::StaticMemberExpression(member) => {
                let object = self.eval(file, &member.object);
                self.member(object, member.property.name.as_str())
            }
            Expression::ComputedMemberExpression(member) => {
                let object = self.eval(file, &member.object);
                match bare(&member.expression) {
                    Expression::NumericLiteral(number) => object.item(number.value as usize),
                    Expression::StringLiteral(name) => {
                        let name = name.value.as_str().unwrap_or_default();
                        self.member(object, name)
                    }
                    _ => match object {
                        Value::List(element) => (*element).clone(),
                        _ => Value::Unknown,
                    },
                }
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                oxc_ast::ast::ChainElement::CallExpression(call) => self.call(file, call),
                oxc_ast::ast::ChainElement::StaticMemberExpression(member) => {
                    let object = self.eval(file, &member.object);
                    self.member(object, member.property.name.as_str())
                }
                _ => Value::Unknown,
            },
            Expression::LogicalExpression(logical) => {
                let left = self.eval(file, &logical.left);
                left.join(self.eval(file, &logical.right))
            }
            Expression::ConditionalExpression(choice) => {
                let left = self.eval(file, &choice.consequent);
                left.join(self.eval(file, &choice.alternate))
            }
            Expression::AssignmentExpression(assignment) => self.eval(file, &assignment.right),
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .last()
                .map_or(Value::Unknown, |last| self.eval(file, last)),
            Expression::ObjectExpression(object) => Value::Object((file, object.node_id.get())),
            Expression::ArrayExpression(array) => {
                let values = array.elements.iter().map(|element| {
                    element
                        .as_expression()
                        .map_or(Value::Unknown, |one| self.eval(file, one))
                });
                Value::Tuple(std::rc::Rc::new(values.collect()))
            }
            Expression::FunctionExpression(function) => Value::Function((file, function.node_id.get())),
            Expression::ArrowFunctionExpression(function) => Value::Function((file, function.node_id.get())),
            Expression::ClassExpression(class) => Value::Class((file, class.node_id.get())),
            _ => Value::Unknown,
        }
    }
}
