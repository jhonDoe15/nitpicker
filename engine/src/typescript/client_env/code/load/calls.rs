//! Calls: helpers that are followed, assertions, and the methods of values that are known.
use super::super::module::member;
use super::eval::Eval;
use super::eval::lists::as_boolean;
use super::values::{Evaluated, State, Thrown, Val};
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl<'m, 'b> Eval<'m, 'b> {
    pub fn call(&mut self, call: &'b CallExpression<'b>) -> Evaluated {
        let first = call.arguments.first().and_then(Argument::as_expression);
        if let Some((object, name)) = member(&call.callee)
            && self.is_zod(object)
        {
            return Ok(self.schema(&name, first));
        }
        if let Some((holder, name)) = self.method_holder(&call.callee)? {
            match holder.state {
                State::Undefined => return Ok(holder),
                State::Schema(keys) => return self.validated(keys, &name, call),
                State::Growing(_) if matches!(name.as_str(), "push" | "unshift") => return self.added(call),
                State::List(entries) => return self.walked(&entries, &name, first),
                _ => {}
            }
        }
        let mut given = Vec::new();
        for argument in &call.arguments {
            match argument.as_expression() {
                Some(expression) => given.push(self.value(expression)?),
                None => return Ok(Val::unknown()),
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
        match self.module.symbol(callee) {
            Some(symbol) => self
                .followed(symbol, &given)
                .map_err(|thrown| self.at_call(thrown, &given, call)),
            None if name == "Boolean" => Ok(as_boolean(given.first())),
            None => Ok(Val::unknown()),
        }
    }

    fn added(&mut self, call: &'b CallExpression<'b>) -> Evaluated {
        for argument in call.arguments.iter().filter_map(Argument::as_expression) {
            self.value(argument)?;
        }
        if let Some((list, _)) = member(&call.callee)
            && call.arguments.iter().any(|argument| !argument.is_spread())
        {
            self.grow(list);
        }
        Ok(Val::unknown())
    }

    /// A helper that is handed the name of a variable fails at the call, not inside itself.
    fn at_call(&self, Thrown(mut causes): Thrown, given: &[Val], call: &CallExpression) -> Thrown {
        for cause in &mut causes {
            if Self::names(given, &cause.name) {
                *cause = self.cause(&cause.name, cause.source, call);
            }
        }
        Thrown(causes)
    }
}
