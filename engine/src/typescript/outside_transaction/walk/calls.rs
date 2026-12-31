use super::super::openers::{self, Callback, Opening};
use super::super::query::chain;
use super::super::report;
use super::super::things::{Callable, Env, Library, Thing};
use super::{Effect, Sink, Walk};
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_span::GetSpan;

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

fn callable<'a>(expression: &'a Expression<'a>) -> Option<Callable<'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(Callable::Arrow(arrow)),
        Expression::FunctionExpression(function) => Some(Callable::Function(function)),
        _ => None,
    }
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn call(&mut self, whole: &'a Expression<'a>, call: &'a CallExpression<'a>, runs: bool) {
        if self.start == Some(call.span.start) {
            self.active = true;
            return;
        }
        if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
            let name = member.property.name.as_str();
            if matches!(name, "then" | "catch" | "finally") {
                self.expression(&member.object, true);
                let in_catch = self.in_catch;
                self.in_catch |= name == "catch";
                self.callbacks(call, false);
                self.in_catch = in_catch;
                return;
            }
            let promise = matches!(&member.object, Expression::Identifier(id) if id.name == "Promise");
            if promise && SETTLES.contains(&name) {
                self.value(call.arguments.first().and_then(Argument::as_expression), true);
                return;
            }
            let functions = call.arguments.iter().filter_map(Argument::as_expression);
            if OVER_ARRAYS.contains(&name) && functions.filter_map(callable).next().is_some() {
                self.expression(&member.object, false);
                self.callbacks(call, runs);
                return;
            }
        }
        if let Some(found) = openers::opening(call)
            && self.opener(call, &found, runs)
        {
            return;
        }
        if self.query(whole, runs, None) {
            for link in chain(whole).1 {
                if let Some(call) = link.call {
                    self.arguments(&call.arguments);
                }
            }
            return;
        }
        if self.inline_call(call, runs) || self.helper(call, runs) {
            self.arguments(&call.arguments);
            return;
        }
        if let Some(member) = call.callee.get_inner_expression().as_member_expression() {
            self.expression(member.object(), false);
        }
        self.arguments(&call.arguments);
    }

    fn callbacks(&mut self, call: &'a CallExpression<'a>, returns_run: bool) {
        for given in call.arguments.iter().filter_map(Argument::as_expression) {
            match (callable(given), given.get_inner_expression()) {
                (Some(function), _) => self.function(function, returns_run),
                (None, Expression::Identifier(id)) if self.local(id, None, returns_run) => {}
                _ => self.expression(given, false),
            }
        }
    }

    fn opener(&mut self, call: &'a CallExpression<'a>, found: &Opening<'a>, runs: bool) -> bool {
        let object = self.world.eval(self.module, found.object, &self.env, 0);
        let Some(client) = openers::outer_client(self.world, object.clone(), found.method) else {
            return false;
        };
        let callback = match found.callback {
            Callback::Given(given) => callable(given),
            Callback::ByHand => return false,
        };
        let mut given = call.arguments.iter().filter_map(Argument::as_expression);
        let joins = given.any(|given| callable(given).is_none() && self.taint.refers(given.span()));
        if joins || client.library == Some(Library::Mikro) || self.taint.refers(found.object.span()) {
            if let Some(function) = callback {
                self.taint.parameter_of(function);
                self.function(function, true);
            }
            return true;
        }
        if matches!(self.sink, Sink::Collect(_)) {
            if let Some(function) = callback {
                self.bind_first(function, Thing::Client(client));
                self.function(function, true);
            }
            return true;
        }
        let ours = self.belongs(&object) || client.id == self.client.id;
        if ours && runs && self.active && !(self.in_catch || self.survives) {
            let span = call.callee.span();
            let text = self.world.module(self.module).text;
            let name: String = text[span.start as usize..span.end as usize]
                .split_whitespace()
                .collect();
            let message = report::nested(&name, self.handle.as_deref());
            self.add(call.span.start, message);
        }
        true
    }

    pub(super) fn add(&mut self, at: u32, message: String) {
        let place = self.world.place(self.module, at);
        if let Sink::Report { file, findings } = &mut self.sink {
            findings.add(file, place, message);
        }
    }

    fn bind_first(&mut self, function: Callable<'a>, thing: Thing<'a>) {
        if let Some(symbol) = function.first_binding().and_then(|id| id.symbol_id.get()) {
            self.env.insert((self.module, symbol), thing);
        }
    }

    fn local(&mut self, id: &IdentifierReference, call: Option<&'a CallExpression<'a>>, runs: bool) -> bool {
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let symbol = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = symbol else { return false };
        let declared = scoping.symbol_declaration(symbol);
        if !self
            .body
            .contains_inclusive(current.semantic.nodes().kind(declared).span())
        {
            return false;
        }
        let Thing::Function(_, function, _) = self.world.declared(self.module, symbol, &Env::new(), 0) else {
            return false;
        };
        let (env, arguments) = match call {
            Some(call) => self.bind(self.module, function.params(), call),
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
