//! Schemas of `zod` that check the environment: which keys they need, and why a check fails.
mod fields;

use super::super::super::apps::Bundler;
use super::super::module::Env;
use super::super::reads::key_text;
use super::eval::Eval;
use super::values::{Cause, Evaluated, State, Thrown, Val};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

type Keys = Vec<(String, bool)>;

/// Methods of an object schema after which it needs the same keys.
const KEEPING: [&str; 20] = [
    "strict",
    "strip",
    "passthrough",
    "loose",
    "catchall",
    "refine",
    "superRefine",
    "transform",
    "pipe",
    "readonly",
    "describe",
    "meta",
    "register",
    "brand",
    "check",
    "overwrite",
    "required",
    "nullable",
    "default",
    "clone",
];

fn set(keys: &mut Keys, more: Keys) {
    keys.retain(|(name, _)| !more.iter().any(|(other, _)| other == name));
    keys.extend(more);
}

/// The names that `pick` and `omit` are given.
fn chosen(argument: Option<&Expression>) -> Option<Vec<String>> {
    let Expression::ObjectExpression(object) = argument?.get_inner_expression() else {
        return None;
    };
    let names = object.properties.iter().map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => key_text(&property.key),
        ObjectPropertyKind::SpreadProperty(_) => None,
    });
    names.collect()
}

impl<'m, 'b> Eval<'m, 'b> {
    fn keys(&self, shape: &'b ObjectExpression<'b>) -> Keys {
        let mut keys = Keys::new();
        for property in &shape.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    if let Some(name) = key_text(&property.key) {
                        set(&mut keys, vec![(name, self.is_required(&property.value))]);
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => match self.shape(Some(&spread.argument)) {
                    Some(more) => set(&mut keys, more),
                    None => keys.clear(),
                },
            }
        }
        keys
    }

    /// The keys of `{ URL: z.string() }`, or of the constant that holds it.
    fn shape(&self, argument: Option<&'b Expression<'b>>) -> Option<Keys> {
        match argument?.get_inner_expression() {
            Expression::ObjectExpression(shape) => Some(self.keys(shape)),
            Expression::Identifier(identifier) => {
                let shape = self.shape(self.module.initializer(identifier));
                shape.filter(|_| self.is_only_read(identifier))
            }
            _ => None,
        }
    }

    /// `z.object({...})`.
    pub fn schema(&self, method: &str, argument: Option<&'b Expression<'b>>) -> Val {
        match method {
            "object" | "strictObject" | "looseObject" => self
                .shape(argument)
                .map_or_else(Val::unknown, |keys| Val::of(State::Schema(keys))),
            _ => Val::unknown(),
        }
    }

    fn is_missing(&self, key: &str, env: &Env) -> bool {
        let is_public = self.app.bundler == Bundler::Next && self.app.is_public(key);
        let provided = self.app.settings.provides(key, env.source);
        !self.module.fills(self.app, key)
            && (self.app.is_left_out(key, env.source) || is_public && (env.is_emptied || !provided))
    }

    /// Why checking `given` against the keys fails.
    fn failures(&self, keys: &Keys, given: &Val, argument: &Expression) -> Vec<Cause> {
        let required = keys.iter().filter(|(_, required)| *required).map(|(name, _)| name);
        match &given.state {
            State::Env(env) => {
                let missing = required.filter(|key| self.is_missing(key, env));
                missing.map(|key| self.cause(key, env.source, argument)).collect()
            }
            State::Object(entries) => {
                let missing = required
                    .filter_map(|key| entries.get(key))
                    .filter(|value| value.is_undefined());
                missing.flat_map(|value| value.causes.clone()).collect()
            }
            _ => Vec::new(),
        }
    }

    fn parsed(&mut self, keys: &Keys, method: &str, argument: Option<&'b Expression<'b>>) -> Evaluated {
        let Some(argument) = argument else {
            return Ok(Val::unknown());
        };
        let given = self.value(argument)?;
        let failures = self.failures(keys, &given, argument);
        match method {
            _ if failures.is_empty() => Ok(Val::unknown()),
            "parse" => Err(Thrown(failures)),
            "parseAsync" => Ok(Val::of(State::Rejected).because(&failures)),
            _ => Ok(Val::of(State::Parsed).because(&failures)),
        }
    }

    /// A method of an object schema.
    pub fn validated(&mut self, mut keys: Keys, method: &str, call: &'b CallExpression<'b>) -> Evaluated {
        let first = call.arguments.first().and_then(Argument::as_expression);
        let changed = match method {
            "parse" | "parseAsync" | "safeParse" => return self.parsed(&keys, method, first),
            "merge" | "and" => match first {
                Some(argument) => match self.value(argument)?.state {
                    State::Schema(more) => Some(more),
                    _ => None,
                },
                None => None,
            },
            "extend" | "safeExtend" => self.shape(first),
            "pick" | "omit" => {
                let Some(names) = chosen(first) else {
                    return Ok(Val::unknown());
                };
                keys.retain(|(name, _)| names.contains(name) == (method == "pick"));
                Some(Keys::new())
            }
            _ => KEEPING.contains(&method).then(Keys::new),
        };
        Ok(match changed {
            Some(more) => {
                set(&mut keys, more);
                Val::of(State::Schema(keys))
            }
            None => Val::unknown(),
        })
    }
}
