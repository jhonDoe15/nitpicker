//! The value of an expression in a browser without the variables that the bundler leaves out.
mod access;
mod compare;
pub(super) mod lists;

use super::super::super::apps::{App, Bundler};
use super::super::module::{Env, Module};
use super::super::reads::key_text;
use super::memo::{Memo, Question};
use super::steady::Kept;
use super::values::{Cause, Evaluated, State, Thrown, Val};
use crate::typescript::client_env::apps::config::literal;
use crate::typescript::resolve::{Modules, with_side_parsed};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Calls and imports followed from the module that loads.
pub const MAX_DEPTH: usize = 4;

pub struct Eval<'m, 'b> {
    pub module: &'m Module<'b>,
    pub app: &'m App,
    memo: &'m Memo,
    file: PathBuf,
    pub depth: usize,
    pub locals: HashMap<SymbolId, Val>,
    /// The lists that code adds to.
    pub grown: HashMap<SymbolId, Val>,
    /// The variables whose absence led to the code that runs.
    pub conditions: Vec<Cause>,
    resolving: HashSet<SymbolId>,
    /// A `?.` of the chain being read found nothing, so the rest of the chain does not run.
    is_cut_short: bool,
}

impl<'m, 'b> Eval<'m, 'b> {
    pub fn new(module: &'m Module<'b>, app: &'m App, memo: &'m Memo, file: &Path, depth: usize) -> Eval<'m, 'b> {
        Eval {
            module,
            app,
            memo,
            file: file.to_path_buf(),
            depth,
            locals: HashMap::new(),
            grown: HashMap::new(),
            conditions: Vec::new(),
            resolving: HashSet::new(),
            is_cut_short: false,
        }
    }

    /// A read of `name` from the environment; `computed` when the code does not spell it out.
    fn read(&self, env: Env, name: &str, computed: bool, at: &impl GetSpan) -> Val {
        if self.module.fills(self.app, name) {
            return Val::unknown();
        }
        let is_public = self.app.bundler == Bundler::Next && self.app.is_public(name);
        let missing = self.app.is_left_out(name, env.source)
            || is_public && (env.is_emptied || computed && !self.app.settings.provides(name, env.source));
        if missing {
            Val::of(State::Undefined).because(&[self.cause(name, env.source, at)])
        } else {
            Val::unknown()
        }
    }

    /// Asks the module that a name is imported from: for its value, or for what a call of it gives.
    pub(super) fn elsewhere(&self, symbol: SymbolId, given: Option<&[Val]>) -> Option<Evaluated> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        let (source, name) = self.module.imported(symbol)?;
        let file = Modules::shared().followed(source, &self.file)?;
        let (depth, process) = (self.depth + 1, self.module.asks_process);
        let question = Question {
            file,
            name,
            given: given.map(<[Val]>::to_vec),
            depth,
            process,
        };
        self.memo.answer(question, |question| {
            let text = crate::engine::source::read_text(&question.file)?;
            with_side_parsed(&question.file.to_string_lossy(), &text, |parsed| {
                let module = Module::of(parsed, self.app, question.process);
                let scoping = module.semantic.scoping();
                let found = scoping.get_binding(scoping.root_scope_id(), question.name.as_str().into())?;
                let mut there = Eval::new(&module, self.app, self.memo, &question.file, question.depth);
                Some(match &question.given {
                    Some(given) => there.followed(found, given),
                    None => there.symbol(found),
                })
            })?
        })
    }

    fn symbol(&mut self, symbol: SymbolId) -> Evaluated {
        if let Some(known) = self.grown.get(&symbol).or_else(|| self.locals.get(&symbol)) {
            return Ok(known.clone());
        }
        if self.module.is_import(symbol) {
            let value = self
                .elsewhere(symbol, None)
                .and_then(Result::ok)
                .unwrap_or_else(Val::unknown);
            return Ok(self.unchanged(symbol, value));
        }
        let mutated = self.module.semantic.scoping().symbol_is_mutated(symbol);
        let Some(declarator) = self.module.declarator(symbol).filter(|_| !mutated) else {
            return Ok(Val::unknown());
        };
        match &declarator.init {
            Some(init) if declarator.id.get_binding_identifier().is_some() && self.resolving.insert(symbol) => {
                let found = self.value(init);
                self.resolving.remove(&symbol);
                found.map(|value| self.unchanged(symbol, value))
            }
            _ => Ok(Val::unknown()),
        }
    }

    fn unchanged(&self, symbol: SymbolId, value: Val) -> Val {
        if self.kept(symbol, &value) == Kept::Same {
            value
        } else {
            Val::unknown()
        }
    }

    /// Runs code that is reached because of `causes`.
    pub fn given<T>(&mut self, causes: &[Cause], run: impl FnOnce(&mut Self) -> T) -> T {
        let nearer = if causes.is_empty() {
            self.conditions.clone()
        } else {
            causes.to_vec()
        };
        let outer = std::mem::replace(&mut self.conditions, nearer);
        let found = run(self);
        self.conditions = outer;
        found
    }

    fn object(&mut self, object: &'b ObjectExpression<'b>) -> Evaluated {
        let mut entries = BTreeMap::new();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = self.value(&property.value)?;
                    match key_text(&property.key) {
                        Some(key) => {
                            entries.insert(key, value);
                        }
                        None => entries.clear(),
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => match self.value(&spread.argument)?.state {
                    State::Object(more) => entries.extend(more),
                    _ => entries.clear(),
                },
            }
        }
        Ok(Val::of(State::Object(entries)))
    }

    fn choice(&mut self, choice: &'b oxc_ast::ast::ConditionalExpression<'b>) -> Evaluated {
        let test = self.value(&choice.test)?;
        let taken = match test.truth() {
            Some(true) => &choice.consequent,
            Some(false) => &choice.alternate,
            None => return Ok(Val::unknown()),
        };
        match self.given(&test.causes, |eval| eval.value(taken)) {
            Ok(value) => Ok(value.under(&test.causes)),
            Err(thrown) => Err(thrown.under(&test.causes)),
        }
    }

    pub fn value(&mut self, expression: &'b Expression<'b>) -> Evaluated {
        let expression = expression.get_inner_expression();
        if let Some(env) = self.module.env(expression) {
            return Ok(Val::of(State::Env(env)));
        }
        if self.is_browser_value(expression) {
            return Ok(Val::of(State::Present));
        }
        Ok(match expression {
            Expression::StringLiteral(_) => {
                literal(expression).map_or_else(Val::unknown, |text| Val::of(State::Text(text)))
            }
            Expression::BooleanLiteral(truth) => Val::truthy(truth.value),
            Expression::NullLiteral(_) => Val::of(State::Null),
            Expression::NumericLiteral(number) if number.value >= 0.0 && number.value.fract() == 0.0 => {
                Val::of(State::Number(number.value as usize))
            }
            Expression::Identifier(identifier) => match self.module.symbol(identifier) {
                Some(symbol) => self.symbol(symbol)?,
                None if identifier.name == "undefined" => Val::of(State::Undefined),
                None => Val::unknown(),
            },
            Expression::StaticMemberExpression(member) => self.named_member(member)?,
            Expression::ComputedMemberExpression(member) => self.keyed_member(member)?,
            Expression::ChainExpression(chain) => self.chain(chain)?,
            Expression::UnaryExpression(unary) => self.unary(unary)?,
            Expression::LogicalExpression(logical) => {
                let left = self.value(&logical.left)?;
                self.logical(logical.operator, left, &logical.right)?
            }
            Expression::BinaryExpression(binary) => self.binary(binary)?,
            Expression::ConditionalExpression(choice) => self.choice(choice)?,
            Expression::ObjectExpression(object) => self.object(object)?,
            Expression::ArrayExpression(list) => self.list(list)?,
            Expression::TemplateLiteral(template) => {
                for each in &template.expressions {
                    self.value(each)?;
                }
                match literal(expression) {
                    Some(text) => Val::of(State::Text(text)),
                    None if template.quasis.iter().any(|quasi| !quasi.value.raw.is_empty()) => Val::of(State::Present),
                    None => Val::unknown(),
                }
            }
            Expression::AwaitExpression(wait) => {
                let awaited = self.value(&wait.argument)?;
                match awaited.state {
                    State::Rejected => return Err(Thrown(awaited.causes)),
                    _ => awaited,
                }
            }
            Expression::SequenceExpression(sequence) => {
                let mut last = Val::unknown();
                for each in &sequence.expressions {
                    last = self.value(each)?;
                }
                last
            }
            Expression::AssignmentExpression(write) => {
                if write.operator.is_assign() {
                    self.value(&write.right)?;
                }
                Val::unknown()
            }
            Expression::NewExpression(new) => self.built(new)?,
            Expression::CallExpression(call) => self.call(call)?,
            _ => Val::unknown(),
        })
    }
}
