//! What a call does with the empty value, and which changes run.
use super::lists::EACH;
use super::{Run, What};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::failures::calls::{Act, Called};
use crate::typescript::failures::reads::values::{Rebuilt, Value};
use crate::typescript::failures::signs::awaited::{function_body, is_awaited};
use crate::typescript::failures::signs::claims;
use crate::typescript::failures::signs::empty::Empty;
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, Expression, NewExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::GetSpan;

/// Members of a change that leave out what they are not given.
const PARTIAL: &[&str] = &["data", "set", "$set", "update", "create", "values"];
/// Members that add to a list, or only pick what is changed.
const ADDING: &[&str] = &["where", "connect", "connectOrCreate", "push", "$push", "$addToSet", "createMany", "include"];

impl<'b> Run<'_, 'b> {
    pub(super) fn call(&mut self, call: &'b CallExpression<'b>) -> Value {
        if let Some((object, name)) = method(call) {
            if let View::Name(root) = view(object)
                && let Some(value) = self.of_language(&root.name, name, call)
            {
                return value;
            }
            let base = self.value_inside(object);
            if base.is_cut {
                return base;
            }
            if base.own && base.is_missing() {
                return self.of_nothing(call, name);
            }
            if base.own && base.is_list() {
                return self.of_list(call, object, name);
            }
            if name == "catch" || name == "finally" || (name == "then" && base.own) {
                return if name == "then" { Value::unknown() } else { base };
            }
        } else {
            self.value(&call.callee);
        }
        let repeats = method(call).is_some_and(|(_, name)| EACH.contains(&name));
        self.loops += usize::from(repeats);
        let given = self.arguments(&call.arguments);
        self.loops -= usize::from(repeats);
        self.runs(call, &given)
    }

    fn of_nothing(&mut self, call: &'b CallExpression<'b>, name: &str) -> Value {
        let is_optional = call.optional || matches!(view(&call.callee), View::Member(member) if member.optional());
        if !is_optional {
            self.has_thrown = true;
            return Value::unknown();
        }
        if let Some(each) = argument(call, 0).filter(|_| matches!(name, "map" | "flatMap" | "forEach")) {
            self.skip_each(call, each);
        }
        Value { is_cut: true, ..Value::empty(Empty::Undefined, true) }
    }

    /// Functions of the language that hand on what they are given.
    fn of_language(&mut self, root: &str, name: &str, call: &'b CallExpression<'b>) -> Option<Value> {
        let is_known = matches!(
            (root, name),
            ("Object", "keys" | "values" | "entries" | "assign")
                | ("Array", "from" | "isArray")
                | ("Promise", "all" | "allSettled")
                | ("JSON", "stringify" | "parse")
        );
        if !is_known {
            return None;
        }
        let given = self.arguments(&call.arguments);
        let first = given.first().cloned().unwrap_or_else(Value::unknown);
        Some(match (root, name) {
            ("Object", "assign") => {
                let is_empty = |value: &Value| value.own && value.own_empty().is_some();
                let is_rebuilt = given.len() > 1 && given.iter().any(is_empty);
                if is_rebuilt { Value::rebuilt(Rebuilt::Object) } else { Value::unknown() }
            }
            ("Object", _) if Self::is_missing_own(&first) => {
                self.has_thrown = true;
                Value::unknown()
            }
            ("Object", _) if first.own_empty().is_some() => Value::empty(Empty::List, true),
            ("Array", "isArray") if first.own => Value::flag(first.is_list(), true),
            ("Object", _) | ("Array", "isArray") => Value::unknown(),
            _ => first,
        })
    }

    pub(super) fn made_object(&mut self, made: &'b NewExpression<'b>) -> Value {
        let given = self.arguments(&made.arguments);
        let name = made.callee.get_identifier_reference().map(|name| name.name.as_str());
        match given.into_iter().next() {
            Some(first) if name == Some("Set") && first.own && first.is_list() => first,
            _ => Value::unknown(),
        }
    }

    /// A value given to a call. A function runs at some time while the call is under way.
    pub(super) fn argument(&mut self, given: &'b Expression<'b>) -> Value {
        if function_body(given).is_none() {
            return self.value(given);
        }
        let (at, before) = (given.span().start, self.known.clone());
        self.inner += 1;
        self.maybe(at, 0, |run| match given.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => drop(run.statements(&body.statements)),
                body => drop(body.as_expression().map(|body| run.value(body))),
            },
            Expression::FunctionExpression(function) => {
                function.body.as_ref().map(|body| run.statements(&body.statements));
            }
            _ => {}
        });
        self.inner -= 1;
        self.has_thrown = false;
        self.join(&before);
        Value::unknown()
    }

    fn runs(&mut self, call: &'b CallExpression<'b>, given: &[Value]) -> Value {
        if !self.has_failed {
            return Value::unknown();
        }
        let start = call.span.start;
        if self.inner == 0 && claims::answers(call, self) {
            self.note(What::Claimed, start);
        }
        let called = Called::of(call, self.nodes.text(call.span));
        if called.act == Some(Act::Read) {
            self.note(What::Read { called }, start);
            return Value::unknown();
        }
        if !called.is_stored_change() || !is_awaited(self.nodes, call) {
            return Value::unknown();
        }
        if self.has_no_ids(&called, call, given) {
            self.note(What::Skipped { called, list: call.span }, start);
            return Value::unknown();
        }
        let is_partial = called.act == Some(Act::Patch) || called.first_word() == "upsert";
        let loses = call
            .arguments
            .iter()
            .any(|argument| argument.as_expression().is_some_and(|argument| self.loses(argument, is_partial)));
        let made = self.note(What::Ran { call, called, takes_place: false, loses }, start);
        Value { made, ..Value::unknown() }
    }

    /// What is stored was made from the empty value and stands for everything there is.
    fn loses(&self, given: &'b Expression<'b>, is_partial: bool) -> bool {
        let value = self.worth.get(&given.get_inner_expression().span()).cloned().or_else(|| match view(given) {
            View::Name(name) => self.known.get(&self.nodes.symbol(name)?).cloned(),
            _ => None,
        });
        match value.and_then(|value| value.rebuilt) {
            Some(Rebuilt::List) => return true,
            Some(Rebuilt::Object) if !is_partial => return true,
            _ => {}
        }
        match given.get_inner_expression() {
            Expression::ObjectExpression(object) => self.member_loses(object, is_partial),
            _ => false,
        }
    }

    fn member_loses(&self, object: &'b ObjectExpression<'b>, is_partial: bool) -> bool {
        let merges = object.properties.iter().any(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(one) if one.key.is_specific_static_name("merge"))
        });
        !merges
            && object.properties.iter().any(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else { return false };
                let name = property.key.static_name();
                let name = name.as_ref().and_then(|name| name.as_str()).unwrap_or_default();
                !ADDING.contains(&name) && self.loses(&property.value, is_partial && PARTIAL.contains(&name))
            })
    }
}
