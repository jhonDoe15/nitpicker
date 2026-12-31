use super::super::chain::chain;
use super::super::openers::{self, Callback, Opening};
use super::super::report;
use super::super::things::{At, Callable, Client, Env, Library, Thing, first_binding};
use super::{Effect, Sink, Walk};
use crate::typescript::value_flow::function_of;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use std::rc::Rc;

pub(super) const OVER_ARRAYS: &[&str] = &[
    "map",
    "forEach",
    "filter",
    "reduce",
    "reduceRight",
    "flatMap",
    "some",
    "every",
    "find",
    "findIndex",
];
const SETTLES: &[&str] = &["all", "allSettled", "race", "any"];

fn over_array(call: &CallExpression, name: &str) -> bool {
    let mut given = call.arguments.iter().filter_map(Argument::as_expression);
    OVER_ARRAYS.contains(&name) && given.any(|given| function_of(given).is_some())
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn call(&mut self, whole: &'a Expression<'a>, call: &'a CallExpression<'a>, runs: bool) {
        if self.start == Some(call.span.start) {
            self.active = true;
            return;
        }
        if self.combinator(call, runs) {
            return;
        }
        if let Some(found) = openers::opening(call)
            && self.opener(call, &found, runs)
        {
            return;
        }
        self.plain(whole, call, runs);
    }

    fn combinator(&mut self, call: &'a CallExpression<'a>, runs: bool) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let name = member.property.name.as_str();
        if matches!(name, "then" | "catch" | "finally") {
            self.expression(&member.object, true);
            self.settled(call, name == "catch");
            return true;
        }
        if self.settles_all(call, &member.object, name) {
            return true;
        }
        if !over_array(call, name) {
            return false;
        }
        self.expression(&member.object, false);
        self.callbacks(call, runs);
        true
    }

    fn settles_all(&mut self, call: &'a CallExpression<'a>, object: &Expression, name: &str) -> bool {
        let promise = matches!(object, Expression::Identifier(id) if id.name == "Promise");
        let settles = promise && SETTLES.contains(&name);
        if settles {
            self.value(call.arguments.first().and_then(Argument::as_expression), true);
        }
        settles
    }

    fn settled(&mut self, call: &'a CallExpression<'a>, catches: bool) {
        let in_catch = self.in_catch;
        self.in_catch |= catches;
        self.callbacks(call, false);
        self.in_catch = in_catch;
    }

    fn plain(&mut self, whole: &'a Expression<'a>, call: &'a CallExpression<'a>, runs: bool) {
        if self.query(whole, runs, None) {
            let calls = chain(whole).1.into_iter().filter_map(|link| link.call);
            calls.for_each(|call| self.arguments(&call.arguments));
            return;
        }
        if !self.inline_call(call, runs)
            && !self.helper(call, runs)
            && let Some(member) = call.callee.get_inner_expression().as_member_expression()
        {
            self.expression(member.object(), false);
        }
        self.arguments(&call.arguments);
    }

    fn callbacks(&mut self, call: &'a CallExpression<'a>, returns_run: bool) {
        for given in call.arguments.iter().filter_map(Argument::as_expression) {
            match (function_of(given), given.get_inner_expression()) {
                (Some(function), _) => self.function(function, returns_run),
                (None, Expression::Identifier(id)) if self.local(id, None, returns_run) => {}
                _ => self.expression(given, false),
            }
        }
    }

    fn opener(&mut self, call: &'a CallExpression<'a>, found: &Opening<'a>, runs: bool) -> bool {
        let object = self.world.eval(At::new(self.module, &self.env), found.object);
        let Some(client) = openers::outer_client(self.world, object.clone(), found.method) else {
            return false;
        };
        let callback = match found.callback {
            Callback::Given(given) => function_of(given),
            Callback::ByHand => return false,
        };
        if self.joins(call, found, &client) {
            if let Some(function) = callback {
                self.taint.parameter_of(function);
                self.function(function, true);
            }
        } else if matches!(self.sink, Sink::Collect(_)) {
            if let Some(function) = callback {
                self.bind_first(function, Thing::Client(client.clone()));
                self.function(function, true);
            }
        } else if self.nests((&object, &client), runs) {
            let name = self.name_at(call.callee.span());
            let message = report::nested(&name, self.handle.as_deref());
            self.add(call.span.start, message);
        }
        true
    }

    fn joins(&self, call: &CallExpression, found: &Opening, client: &Client) -> bool {
        let mut given = call.arguments.iter().filter_map(Argument::as_expression);
        given.any(|given| function_of(given).is_none() && self.taint.refers(given.span()))
            || client.library == Some(Library::Mikro)
            || self.taint.refers(found.object.span())
    }

    fn nests(&mut self, (object, client): (&Thing<'a>, &Rc<Client>), runs: bool) -> bool {
        let ours = self.belongs(object) || client.id == self.client.id;
        ours && runs && self.active && !self.forgiven()
    }

    pub(super) fn add(&mut self, at: u32, message: String) {
        let place = self.world.place(self.module, at);
        if let Sink::Report { file, findings } = &mut self.sink {
            findings.add(file, place, message);
        }
    }

    fn bind_first(&mut self, function: Callable<'a>, thing: Thing<'a>) {
        if let Some(symbol) = first_binding(function).and_then(|id| id.symbol_id.get()) {
            self.env.insert((self.module, symbol), thing);
        }
    }

    fn local_function(&mut self, id: &IdentifierReference) -> Option<(SymbolId, Callable<'a>)> {
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let symbol = scoping.get_reference(id.reference_id.get()?).symbol_id()?;
        let declared = scoping.symbol_declaration(symbol);
        let span = current.semantic.nodes().kind(declared).span();
        if !self.body.contains_inclusive(span) {
            return None;
        }
        let env = Env::new();
        match self.world.declared(At::new(self.module, &env), symbol) {
            Thing::Function(_, function, _) => Some((symbol, function)),
            _ => None,
        }
    }

    fn local(&mut self, id: &IdentifierReference, call: Option<&'a CallExpression<'a>>, runs: bool) -> bool {
        let Some((symbol, function)) = self.local_function(id) else {
            return false;
        };
        let (env, arguments) = match call {
            Some(call) => self.bind(self.module, function.parameters(), call),
            None => (Env::new(), String::new()),
        };
        let state = [runs, self.active, self.in_catch, self.survives];
        if self.inlined.insert((symbol, state, arguments)) {
            self.env.extend(env);
            self.function(function, runs);
        }
        true
    }

    fn inline_call(&mut self, call: &'a CallExpression<'a>, runs: bool) -> bool {
        match call.callee.get_inner_expression() {
            Expression::Identifier(id) => self.local(id, Some(call), runs),
            _ => false,
        }
    }

    pub(super) fn record(&mut self, effect: Effect) {
        if let Sink::Collect(found) = &mut self.sink {
            found.push(effect);
        }
    }
}
