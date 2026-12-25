//! What a call does with the empty value, and which changes run.
use super::lists::EACH;
use super::{Run, What};
use crate::typescript::failures::calls::view::{View, argument, method, options, property, view};
use crate::typescript::failures::calls::{Act, Called, hands_on};
use crate::typescript::failures::reads::values::{Rebuilt, Value};
use crate::typescript::failures::signs::awaited::{function_body, is_awaited};
use crate::typescript::failures::signs::claims;
use crate::typescript::failures::signs::empty::Empty;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, Expression, NewExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::GetSpan;

/// Members of a change that leave out what they are not given.
const PARTIAL: &[&str] = &["data", "set", "$set", "update", "values"];
/// Members that add to a list, or only pick what is changed.
const ADDING: &[&str] = &[
    "where",
    "connect",
    "connectOrCreate",
    "push",
    "$push",
    "$addToSet",
    "createMany",
    "include",
    "create",
    "$setOnInsert",
];
/// Calls that store each row of a list they are given, and leave all other rows alone.
const SAVING_ROWS: &[&str] = &[
    "save",
    "saveAll",
    "saveMany",
    "insertMany",
    "upsertMany",
    "bulkSave",
    "bulkPut",
    "bulkWrite",
    "bulkCreate",
    "putMany",
];
const CHECKING: &[&str] = &["assert", "invariant"];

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
        self.tells(call);
        if self.stops(call, &given) {
            self.has_thrown = true;
            return Value::unknown();
        }
        self.runs(call, &given)
    }

    /// The call never returns, or it checks the empty value and throws.
    fn stops(&self, call: &'b CallExpression<'b>, given: &[Value]) -> bool {
        if !self.has_failed {
            return false;
        }
        let name = words(Called::named(&call.callee).root());
        let is_check = name.first().is_some_and(|word| CHECKING.contains(&word.as_str()));
        // `assertNotEmpty(sessions)` says itself what it asks for.
        let is_refused = |value: &Value| value.own && (name.len() > 1 || value.truth() != Some(true));
        let is_empty = given.first().is_some_and(|value| {
            value.own && (value.truth() != Some(true) || value.is_list()) && self.scope.refuses(call, value.is_list())
        });
        (is_check && given.iter().any(is_refused)) || is_empty || self.scope.stops(call)
    }

    /// `warnings.push(..)` that runs because nothing was found: the list says that something went wrong.
    fn tells(&mut self, call: &'b CallExpression<'b>) {
        if let Some((list, "push" | "add" | "set")) = method(call).filter(|_| self.because && self.has_failed)
            && let View::Name(list) = view(list)
        {
            self.counted.extend(self.nodes.symbol(list));
        }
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
        Value {
            is_cut: true,
            ..Value::empty(Empty::Undefined, true)
        }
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
                if is_rebuilt {
                    Value::rebuilt(Rebuilt::Object)
                } else {
                    Value::unknown()
                }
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
        if self.only_builds(call) {
            return Value::unknown();
        }
        if self.has_no_ids(&called, call, given) {
            self.note(
                What::Skipped {
                    called,
                    list: call.span,
                },
                start,
            );
            return Value::unknown();
        }
        let is_partial = called.act == Some(Act::Patch) || called.first_word() == "upsert";
        let is_merged =
            options(call).any(|given| property(given, "merge").or(property(given, "mergeFields")).is_some());
        let saves_rows = SAVING_ROWS.contains(&called.name.as_str()) && call.arguments.len() == 1;
        let mut arguments = call.arguments.iter().filter_map(|argument| argument.as_expression());
        let loses = !is_merged && arguments.any(|argument| self.loses(argument, is_partial, saves_rows));
        let made = self.note(
            What::Ran {
                call,
                called,
                takes_place: false,
                loses,
            },
            start,
        );
        Value {
            made,
            ..Value::unknown()
        }
    }

    /// What the call makes is only used to call something on it: `createStore({ .. }).lookup(key)`.
    fn only_builds(&self, call: &'b CallExpression<'b>) -> bool {
        let is_plain = matches!(view(&call.callee), View::Name(_));
        let (_, above) = self.nodes.above(call.node_id.get());
        is_plain && matches!(above, AstKind::StaticMemberExpression(member) if !hands_on(&member.property.name))
    }

    /// What is stored was made from the empty value and stands for everything there is.
    fn loses(&self, given: &'b Expression<'b>, is_partial: bool, saves_rows: bool) -> bool {
        let value = self
            .worth
            .get(&given.get_inner_expression().span())
            .cloned()
            .or_else(|| match view(given) {
                View::Name(name) => self.known.get(&self.nodes.symbol(name)?).cloned(),
                _ => None,
            });
        match value.and_then(|value| value.rebuilt) {
            Some(Rebuilt::List) => return !saves_rows,
            Some(Rebuilt::Object) if !is_partial => return true,
            _ => {}
        }
        match given.get_inner_expression() {
            Expression::ObjectExpression(object) => self.member_loses(object, is_partial),
            _ => false,
        }
    }

    fn member_loses(&self, object: &'b ObjectExpression<'b>, is_partial: bool) -> bool {
        object.properties.iter().any(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return false;
            };
            let name = property.key.static_name();
            let name = name.as_ref().and_then(|name| name.as_str()).unwrap_or_default();
            !ADDING.contains(&name) && self.loses(&property.value, is_partial && PARTIAL.contains(&name), false)
        })
    }
}
