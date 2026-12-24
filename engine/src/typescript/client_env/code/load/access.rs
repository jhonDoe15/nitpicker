//! What throws on a value that is surely missing: a member read, a method call and `new URL`.
use super::super::module::member;
use super::eval::Eval;
use super::values::{Evaluated, State, Thrown, Val};
use oxc_ast::ast::{Argument, Expression};

impl<'m, 'b> Eval<'m, 'b> {
    /// `a?.b()`: the parts say themselves which of them is optional.
    pub(super) fn chain(&mut self, chain: &'b oxc_ast::ast::ChainExpression<'b>) -> Evaluated {
        match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => self.call(call),
            oxc_ast::ast::ChainElement::TSNonNullExpression(inner) => self.value(&inner.expression),
            other => {
                let Some(found) = other.as_member_expression() else {
                    return Ok(Val::unknown());
                };
                let holder = self.value(found.object())?;
                match (&holder.state, found.static_property_name()) {
                    (State::Env(env), Some(name)) => {
                        Ok(self.read(*env, name.as_str().unwrap_or_default(), false, chain.span))
                    }
                    (State::Undefined, _) if found.optional() => Ok(Val::of(State::Undefined)),
                    (State::Undefined, _) if !holder.causes.is_empty() => Err(Thrown(holder.causes)),
                    _ => Ok(Val::unknown()),
                }
            }
        }
    }

    pub(super) fn built(&mut self, new: &'b oxc_ast::ast::NewExpression<'b>) -> Evaluated {
        let mut given = Vec::new();
        for argument in new.arguments.iter().filter_map(Argument::as_expression) {
            given.push(self.value(argument)?);
        }
        let is_url = matches!(new.callee.get_inner_expression(), Expression::Identifier(name) if name.name == "URL");
        match given.as_slice() {
            [only] if is_url && only.is_undefined() && !only.causes.is_empty() => Err(Thrown(only.causes.clone())),
            _ => Ok(Val::unknown()),
        }
    }

    /// Whether `object.name` is the read of a method of a value that is surely missing.
    pub fn method_holder(&mut self, callee: &'b Expression<'b>) -> Result<Option<(Val, String)>, Thrown> {
        let Some((object, name)) = member(callee) else {
            return Ok(None);
        };
        let optional = callee.as_member_expression().is_some_and(|found| found.optional());
        let holder = self.value(object)?;
        match (holder.is_undefined(), optional) {
            (true, false) if !holder.causes.is_empty() => Err(Thrown(holder.causes)),
            (true, _) => Ok(None),
            _ => Ok(Some((holder, name))),
        }
    }
}
