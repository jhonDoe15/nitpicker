//! Calls: helpers that are followed, and schemas of `zod` that check the environment.
use super::super::module::member;
use super::super::reads::key_text;
use super::eval::Eval;
use super::values::{Cause, Evaluated, State, Thrown, Val};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

/// Types that do not accept a missing value.
const REQUIRED: [&str; 8] = ["string", "url", "email", "uuid", "number", "boolean", "enum", "literal"];
const LENIENT: [&str; 6] = ["optional", "default", "nullish", "catch", "prefault", "exactOptional"];

impl<'m, 'b> Eval<'m, 'b> {
    fn is_zod(&self, expression: &Expression) -> bool {
        let Expression::Identifier(identifier) = expression.get_inner_expression() else {
            return false;
        };
        let imported = self.module.symbol(identifier).and_then(|symbol| self.module.imported(symbol));
        imported.is_some_and(|(source, _)| source == "zod" || source.starts_with("zod/"))
    }

    /// `z.string().url()` and the like, which fail on a missing value.
    fn is_required(&mut self, schema: &'b Expression<'b>) -> bool {
        match schema.get_inner_expression() {
            Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                Expression::StaticMemberExpression(part) => {
                    let name = part.property.name.as_str();
                    match self.is_zod(&part.object) {
                        true => REQUIRED.contains(&name),
                        false => !LENIENT.contains(&name) && self.is_required(&part.object),
                    }
                }
                _ => false,
            },
            Expression::Identifier(identifier) => {
                let init = self.module.initializer(identifier);
                init.is_some_and(|init| self.is_required(init))
            }
            _ => false,
        }
    }

    fn keys(&mut self, shape: &'b ObjectExpression<'b>) -> Vec<String> {
        let mut keys = Vec::new();
        for property in &shape.properties {
            if let ObjectPropertyKind::ObjectProperty(property) = property
                && self.is_required(&property.value)
            {
                keys.extend(key_text(&property.key));
            }
        }
        keys
    }

    fn shape(&mut self, argument: Option<&'b Expression<'b>>) -> Vec<String> {
        match argument.map(Expression::get_inner_expression) {
            Some(Expression::ObjectExpression(shape)) => self.keys(shape),
            Some(Expression::Identifier(identifier)) => {
                let init = self.module.initializer(identifier);
                self.shape(init)
            }
            _ => Vec::new(),
        }
    }

    /// Why checking `given` against the keys fails.
    fn failures(&self, keys: &[String], given: &Val, place: (usize, usize)) -> Vec<Cause> {
        let file = self.module.parsed.path.to_string();
        match &given.state {
            State::Env(env) => keys
                .iter()
                .filter(|key| {
                    self.app.is_left_out(key, env.source) || self.is_emptied_public(key, env.source, env.is_emptied)
                })
                .map(|key| Cause { name: key.clone(), file: file.clone(), place })
                .collect(),
            State::Object(entries) => keys
                .iter()
                .filter_map(|key| entries.get(key))
                .filter(|value| value.is_undefined())
                .flat_map(|value| value.causes.clone())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Next.js leaves the environment object itself empty.
    fn is_emptied_public(&self, key: &str, source: super::super::super::apps::names::Source, emptied: bool) -> bool {
        let is_next = self.app.bundler == super::super::super::apps::Bundler::Next;
        is_next && self.app.is_public(key) && (emptied || !self.app.settings.provides(key, source))
    }

    fn validated(&mut self, holder: Val, name: &str, call: &'b CallExpression<'b>) -> Evaluated {
        let State::Schema(mut keys) = holder.state else {
            return Ok(Val::unknown());
        };
        let first = call.arguments.first().and_then(Argument::as_expression);
        match name {
            "parse" | "parseAsync" | "safeParse" | "safeParseAsync" => {
                let Some(argument) = first else {
                    return Ok(Val::unknown());
                };
                let given = self.value(argument)?;
                let place = self.module.place(oxc_span::GetSpan::span(argument));
                let failures = self.failures(&keys, &given, place);
                match name.starts_with("safe") {
                    true => Ok(Val::of(State::Parsed).because(&failures)),
                    false if failures.is_empty() => Ok(Val::unknown()),
                    false => Err(Thrown(failures)),
                }
            }
            "merge" | "and" => {
                if let Some(argument) = first
                    && let State::Schema(more) = self.value(argument)?.state
                {
                    keys.extend(more);
                }
                Ok(Val::of(State::Schema(keys)))
            }
            "extend" => {
                keys.extend(self.shape(first));
                Ok(Val::of(State::Schema(keys)))
            }
            "partial" | "optional" => Ok(Val::unknown()),
            _ => Ok(Val::of(State::Schema(keys))),
        }
    }

    pub fn call(&mut self, call: &'b CallExpression<'b>) -> Evaluated {
        if let Some((object, name)) = member(&call.callee)
            && self.is_zod(object)
        {
            let first = call.arguments.first().and_then(Argument::as_expression);
            return Ok(match name.as_str() {
                "object" | "strictObject" | "looseObject" => Val::of(State::Schema(self.shape(first))),
                _ => Val::unknown(),
            });
        }
        if let Some((holder, name)) = self.method_holder(&call.callee)?
            && matches!(holder.state, State::Schema(_))
        {
            return self.validated(holder, &name, call);
        }
        let mut given = Vec::new();
        for argument in &call.arguments {
            match argument.as_expression() {
                Some(expression) => given.push(self.value(expression)?),
                None => given.push(Val::unknown()),
            }
        }
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return Ok(Val::unknown());
        };
        let name = callee.name.as_str();
        if let Some(first) = given.first().filter(|_| matches!(name, "invariant" | "assert"))
            && first.truth() == Some(false)
            && !first.causes.is_empty()
        {
            return Err(Thrown(first.causes.clone()));
        }
        if name == "Boolean" {
            return Ok(match given.first().and_then(Val::truth) {
                Some(truth) => Val::of(State::Bool(truth)).because(&given[0].causes),
                None => Val::unknown(),
            });
        }
        let Some(symbol) = self.module.symbol(callee) else {
            return Ok(Val::unknown());
        };
        self.followed(symbol, &given).map_err(|thrown| self.at_call(thrown, &given, call))
    }

    /// A helper that is handed the name of a variable fails at the call, not inside itself.
    fn at_call(&self, Thrown(mut causes): Thrown, given: &[Val], call: &CallExpression) -> Thrown {
        for cause in &mut causes {
            if given.iter().any(|each| matches!(&each.state, State::Text(text) if *text == cause.name)) {
                cause.file = self.module.parsed.path.to_string();
                cause.place = self.module.place(call.span);
            }
        }
        Thrown(causes)
    }
}
