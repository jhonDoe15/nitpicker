//! Members: what they hold, and what throws on a value that is surely missing.
use super::super::super::module::member;
use super::super::values::{Evaluated, State, Thrown, Val};
use super::Eval;
use crate::typescript::client_env::apps::config::literal;
use oxc_ast::ast::{
    Argument, ChainElement, ChainExpression, ComputedMemberExpression, Expression, NewExpression,
    StaticMemberExpression,
};

impl<'b> Eval<'_, 'b> {
    /// `a?.b.c()`: a missing start that a `?.` follows ends the whole chain.
    pub(super) fn chain(&mut self, chain: &'b ChainExpression<'b>) -> Evaluated {
        let outer = std::mem::replace(&mut self.is_cut_short, false);
        let found = match &chain.expression {
            ChainElement::CallExpression(call) => self.call(call),
            ChainElement::TSNonNullExpression(inner) => self.value(&inner.expression),
            ChainElement::StaticMemberExpression(member) => self.named_member(member),
            ChainElement::ComputedMemberExpression(member) => self.keyed_member(member),
            ChainElement::PrivateFieldExpression(_) => Ok(Val::unknown()),
        };
        self.is_cut_short = outer;
        found
    }

    /// What asking a missing value for a member gives, or `None` when the value is not surely missing.
    fn asked_of_nothing(&mut self, holder: &Val, optional: bool) -> Result<Option<Val>, Thrown> {
        if holder.is_nothing() && (optional || self.is_cut_short) {
            self.is_cut_short = true;
            return Ok(Some(Val::of(State::Undefined).because(&holder.causes)));
        }
        if holder.is_undefined() && !holder.causes.is_empty() {
            Err(Thrown(holder.causes.clone()))
        } else {
            Ok(None)
        }
    }

    pub(super) fn built(&mut self, new: &'b NewExpression<'b>) -> Evaluated {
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

    /// The object and name of a called method. An object that is undefined here ended its chain.
    pub(in super::super) fn method_holder(
        &mut self,
        callee: &'b Expression<'b>,
    ) -> Result<Option<(Val, String)>, Thrown> {
        let Some((object, name)) = member(callee) else {
            return Ok(None);
        };
        let optional = callee
            .as_member_expression()
            .is_some_and(oxc_ast::ast::MemberExpression::optional);
        let holder = self.value(object)?;
        match self.asked_of_nothing(&holder, optional)? {
            Some(nothing) => Ok(Some((nothing, name))),
            None => Ok((!holder.is_nothing()).then_some((holder, name))),
        }
    }

    pub(super) fn named_member(&mut self, member: &'b StaticMemberExpression<'b>) -> Evaluated {
        let holder = self.value(&member.object)?;
        if let Some(nothing) = self.asked_of_nothing(&holder, member.optional)? {
            return Ok(nothing);
        }
        let name = member.property.name.as_str();
        Ok(match &holder.state {
            State::Env(env) => self.read(*env, name, false, member),
            State::Parsed if name == "success" && !holder.causes.is_empty() => {
                Val::truthy(false).because(&holder.causes)
            }
            State::Object(entries) => entries.get(name).cloned().unwrap_or_else(Val::unknown),
            State::Growing(true) if name == "length" => Val::of(State::Positive).because(&holder.causes),
            State::List(entries) if name == "length" => Val::of(State::Number(entries.len())).because(&holder.causes),
            _ => Val::unknown(),
        })
    }

    pub(super) fn keyed_member(&mut self, member: &'b ComputedMemberExpression<'b>) -> Evaluated {
        let holder = self.value(&member.object)?;
        if let Some(nothing) = self.asked_of_nothing(&holder, member.optional)? {
            return Ok(nothing);
        }
        let key = self.value(&member.expression)?;
        let State::Text(name) = &key.state else {
            return Ok(Val::unknown());
        };
        Ok(match &holder.state {
            State::Env(env) => self.read(*env, name, literal(&member.expression).is_none(), member),
            State::Object(entries) => entries.get(name).cloned().unwrap_or_else(Val::unknown),
            _ => Val::unknown(),
        })
    }
}
