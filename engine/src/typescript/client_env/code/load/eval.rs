//! The value of an expression in a browser without the variables that the bundler leaves out.
use super::super::super::apps::{App, Bundler};
use super::super::module::{Env, Module, literal};
use super::super::reads::key_text;
use super::values::{Cause, Evaluated, State, Thrown, Val};
use crate::typescript::resolve::{Modules, with_side_parsed};
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Calls and imports followed from the module that loads.
pub const MAX_DEPTH: usize = 4;

pub struct Eval<'m, 'b> {
    pub module: &'m Module<'b>,
    pub app: &'m App,
    pub file: PathBuf,
    pub depth: usize,
    pub locals: HashMap<SymbolId, Val>,
    resolving: HashSet<SymbolId>,
}

impl<'m, 'b> Eval<'m, 'b> {
    pub fn new(module: &'m Module<'b>, app: &'m App, file: &Path, depth: usize) -> Eval<'m, 'b> {
        Eval { module, app, file: file.to_path_buf(), depth, locals: HashMap::new(), resolving: HashSet::new() }
    }

    fn cause(&self, name: &str, span: oxc_span::Span) -> Vec<Cause> {
        let file = self.module.parsed.path.to_string();
        vec![Cause { name: name.to_string(), file, place: self.module.place(span) }]
    }

    /// A read of `name` from the environment; `computed` when the code does not spell it out.
    pub fn read(&self, env: Env, name: &str, computed: bool, span: oxc_span::Span) -> Val {
        let is_computed_public = computed && self.app.bundler == Bundler::Next && self.app.is_public(name);
        let missing = self.app.is_left_out(name, env.source)
            || is_computed_public && !self.app.settings.provides(name, env.source)
            || env.is_emptied && self.app.bundler == Bundler::Next && self.app.is_public(name);
        match missing {
            true => Val::of(State::Undefined).because(&self.cause(name, span)),
            false => Val::unknown(),
        }
    }

    /// Looks into the module that a name is imported from.
    pub fn elsewhere<R>(&self, symbol: SymbolId, run: impl FnOnce(&mut Eval, SymbolId) -> R) -> Option<R> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        let (source, name) = self.module.imported(symbol)?;
        let file = Modules::shared().followed(source, &self.file)?;
        let text = crate::engine::source::read_text(&file)?;
        with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
            let module = Module::of(parsed, self.app, true);
            let scoping = module.semantic.scoping();
            let found = scoping.get_binding(scoping.root_scope_id(), name.as_str().into())?;
            Some(run(&mut Eval::new(&module, self.app, &file, self.depth + 1), found))
        })?
    }

    pub fn symbol(&mut self, symbol: SymbolId) -> Evaluated {
        if let Some(known) = self.locals.get(&symbol) {
            return Ok(known.clone());
        }
        if self.module.is_import(symbol) {
            let found = self.elsewhere(symbol, |there, found| there.symbol(found));
            return Ok(found.and_then(Result::ok).unwrap_or_else(Val::unknown));
        }
        let mutated = self.module.semantic.scoping().symbol_is_mutated(symbol);
        let Some(declarator) = self.module.declarator(symbol).filter(|_| !mutated) else {
            return Ok(Val::unknown());
        };
        match &declarator.init {
            Some(init) if declarator.id.get_binding_identifier().is_some() && self.resolving.insert(symbol) => {
                let found = self.value(init);
                self.resolving.remove(&symbol);
                found
            }
            _ => Ok(Val::unknown()),
        }
    }

    /// A member of a value, which throws when the value is surely missing.
    fn member(&mut self, expression: &'b Expression<'b>) -> Evaluated {
        let (object, key, optional) = match expression {
            Expression::StaticMemberExpression(member) => {
                let key = Val::of(State::Text(member.property.name.to_string()));
                (&member.object, key, member.optional)
            }
            Expression::ComputedMemberExpression(member) => {
                (&member.object, self.value(&member.expression)?, member.optional)
            }
            _ => return Ok(Val::unknown()),
        };
        let holder = self.value(object)?;
        let name = match &key.state {
            State::Text(name) => Some(name.clone()),
            _ => None,
        };
        match (&holder.state, name) {
            (State::Env(env), Some(name)) => {
                let written = match expression {
                    Expression::ComputedMemberExpression(member) => literal(&member.expression).is_some(),
                    _ => true,
                };
                Ok(self.read(*env, &name, !written, expression.span()))
            }
            (State::Undefined, _) if optional => Ok(Val::of(State::Undefined)),
            (State::Undefined, _) if !holder.causes.is_empty() => Err(Thrown(holder.causes)),
            (State::Parsed, Some(name)) if name == "success" && !holder.causes.is_empty() => {
                Ok(Val::of(State::Bool(false)).because(&holder.causes))
            }
            (State::Object(entries), Some(name)) => Ok(entries.get(&name).cloned().unwrap_or_else(Val::unknown)),
            _ => Ok(Val::unknown()),
        }
    }

    fn logical(&mut self, operator: LogicalOperator, left: Val, right: &'b Expression<'b>) -> Evaluated {
        let decided = match operator {
            LogicalOperator::And => left.truth(),
            LogicalOperator::Or => left.truth().map(|truth| !truth),
            LogicalOperator::Coalesce => match left.state {
                State::Unknown => None,
                State::Undefined => Some(true),
                _ => Some(false),
            },
        };
        match decided {
            Some(true) => Ok(self.value(right)?.because(&left.causes)),
            Some(false) => Ok(left),
            None => Ok(Val::unknown()),
        }
    }

    fn compared(&mut self, operator: BinaryOperator, left: Val, right: Val) -> Val {
        let loose = matches!(operator, BinaryOperator::Equality | BinaryOperator::Inequality);
        let same = match (&left.state, &right.state) {
            (State::Undefined, State::Undefined) => Some(true),
            (State::Undefined, State::Text(_) | State::Bool(_)) => Some(false),
            (State::Text(_) | State::Bool(_), State::Undefined) => Some(false),
            (State::Text(one), State::Text(other)) => Some(one == other),
            (State::Bool(one), State::Bool(other)) => Some(one == other),
            _ => None,
        };
        let negated = matches!(operator, BinaryOperator::Inequality | BinaryOperator::StrictInequality);
        let is_equality =
            loose || matches!(operator, BinaryOperator::StrictEquality | BinaryOperator::StrictInequality);
        match same.filter(|_| is_equality) {
            Some(same) => Val::of(State::Bool(same != negated)).because(&left.causes).because(&right.causes),
            None => Val::unknown(),
        }
    }

    pub fn value(&mut self, expression: &'b Expression<'b>) -> Evaluated {
        let expression = expression.get_inner_expression();
        if let Some(env) = self.module.env(expression) {
            return Ok(Val::of(State::Env(env)));
        }
        Ok(match expression {
            Expression::StringLiteral(_) => {
                literal(expression).map_or_else(Val::unknown, |text| Val::of(State::Text(text)))
            }
            Expression::BooleanLiteral(truth) => Val::of(State::Bool(truth.value)),
            Expression::NullLiteral(_) => Val::of(State::Bool(false)),
            Expression::Identifier(identifier) => match self.module.symbol(identifier) {
                Some(symbol) => self.symbol(symbol)?,
                None if identifier.name == "undefined" => Val::of(State::Undefined),
                None => Val::unknown(),
            },
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                self.member(expression)?
            }
            Expression::ChainExpression(chain) => self.chain(chain)?,
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Typeof => {
                match unary.argument.get_inner_expression() {
                    Expression::Identifier(name) if matches!(name.name.as_str(), "window" | "document") => {
                        Val::of(State::Text("object".to_string()))
                    }
                    other => {
                        let value = self.value(other)?;
                        match value.is_undefined() {
                            true => Val::of(State::Text("undefined".to_string())).because(&value.causes),
                            false => Val::unknown(),
                        }
                    }
                }
            }
            Expression::UnaryExpression(unary) => {
                let value = self.value(&unary.argument)?;
                match value.truth().filter(|_| unary.operator == UnaryOperator::LogicalNot) {
                    Some(truth) => Val::of(State::Bool(!truth)).because(&value.causes),
                    None => Val::unknown(),
                }
            }
            Expression::LogicalExpression(logical) => {
                let left = self.value(&logical.left)?;
                self.logical(logical.operator, left, &logical.right)?
            }
            Expression::BinaryExpression(binary) => {
                let (left, right) = (self.value(&binary.left)?, self.value(&binary.right)?);
                self.compared(binary.operator, left, right)
            }
            Expression::ConditionalExpression(choice) => {
                let test = self.value(&choice.test)?;
                match test.truth() {
                    Some(true) => self.value(&choice.consequent)?.because(&test.causes),
                    Some(false) => self.value(&choice.alternate)?.because(&test.causes),
                    None => Val::unknown(),
                }
            }
            Expression::ObjectExpression(object) => {
                let mut entries = HashMap::new();
                for property in &object.properties {
                    if let ObjectPropertyKind::ObjectProperty(property) = property {
                        let value = self.value(&property.value)?;
                        if let Some(key) = key_text(&property.key) {
                            entries.insert(key, value);
                        }
                    }
                }
                Val::of(State::Object(entries))
            }
            Expression::ArrayExpression(list) => {
                for each in list.elements.iter().filter_map(|each| each.as_expression()) {
                    self.value(each)?;
                }
                Val::unknown()
            }
            Expression::TemplateLiteral(template) => {
                for each in &template.expressions {
                    self.value(each)?;
                }
                match literal(expression) {
                    Some(text) => Val::of(State::Text(text)),
                    None if template.quasis.iter().any(|quasi| !quasi.value.raw.is_empty()) => {
                        Val::of(State::Bool(true))
                    }
                    None => Val::unknown(),
                }
            }
            Expression::AwaitExpression(wait) => self.value(&wait.argument)?,
            Expression::SequenceExpression(sequence) => {
                let mut last = Val::unknown();
                for each in &sequence.expressions {
                    last = self.value(each)?;
                }
                last
            }
            Expression::AssignmentExpression(write) => {
                self.value(&write.right)?;
                Val::unknown()
            }
            Expression::NewExpression(new) => self.built(new)?,
            Expression::CallExpression(call) => self.call(call)?,
            _ => Val::unknown(),
        })
    }
}
