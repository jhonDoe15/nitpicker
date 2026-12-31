use super::super::openers;
use super::super::report;
use super::super::things::{At, Callable, Env, Library, Thing};
use super::taint::Taint;
use super::{Effect, Scope, Sink, Walk};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, FormalParameter, FormalParameters};
use oxc_span::GetSpan;
use std::fmt::Write;
use std::rc::Rc;

const MAX_DEPTH: usize = 8;

struct Target<'a> {
    module: usize,
    function: Callable<'a>,
    this: Option<Rc<Thing<'a>>>,
}

fn memo_key(target: &Target, arguments: &str) -> String {
    let receiver = match target.this.as_deref() {
        Some(Thing::Instance(at, class)) => format!("{at}:{}", class.span.start),
        _ => String::new(),
    };
    let start = target.function.span().start;
    format!("{}:{start}:{receiver}:{arguments}", target.module)
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn helper(&mut self, call: &'a CallExpression<'a>, runs: bool) -> bool {
        if !runs || !self.active || self.taint.refers(call.span) {
            return false;
        }
        let callee = self.world.eval(At::new(self.module, &self.env), &call.callee);
        let Thing::Function(module, function, this) = callee else {
            return false;
        };
        let target = Target { module, function, this };
        let effects = self.effects(&target, call);
        if matches!(self.sink, Sink::Collect(_)) {
            self.pass_on(&effects);
        } else if let Some(effect) = self.outside(&effects) {
            let message = self.through(call, effect);
            self.add(call.span.start, message);
        }
        true
    }

    fn pass_on(&mut self, effects: &[Effect]) {
        for effect in effects {
            let mut effect = effect.clone();
            effect.exempt |= effect.writes && self.forgiven();
            self.record(effect);
        }
    }

    fn outside<'e>(&self, effects: &'e [Effect]) -> Option<&'e Effect> {
        let write = effects.iter().find(|effect| effect.writes && !effect.exempt);
        let read = || {
            effects
                .iter()
                .find(|effect| !effect.writes && self.written.contains(&effect.table.to_lowercase()))
        };
        write.filter(|_| !self.forgiven()).or_else(read)
    }

    fn through(&mut self, call: &'a CallExpression<'a>, effect: &Effect) -> String {
        let name = self.name_at(call.callee.span());
        let line = self.world.place(effect.module, effect.at).0;
        let place = format!("{}:{line}", self.world.relative(effect.module));
        let found = report::Helper {
            name: &name,
            place: &place,
            writes: effect.writes,
            takes_options: self.client.library == Some(Library::Sequelize),
        };
        report::helper(&found, self.handle.as_deref())
    }

    pub(super) fn bind(
        &mut self,
        module: usize,
        parameters: &'a FormalParameters<'a>,
        call: &'a CallExpression<'a>,
    ) -> (Env<'a>, String) {
        let mut env = Env::new();
        let mut key = String::new();
        for (index, parameter) in parameters.items.iter().enumerate() {
            let thing = self.passed((module, index), parameter, call);
            let BindingPattern::BindingIdentifier(id) = &parameter.pattern else {
                continue;
            };
            let Some(thing) = thing else { continue };
            let client = self.world.client_of(&thing);
            let client = client.map_or_else(String::new, |client| client.id.clone());
            let _ = write!(key, "{index}={client};");
            env.extend(id.symbol_id.get().map(|symbol| ((module, symbol), thing)));
        }
        (env, key)
    }

    fn passed(
        &mut self,
        (module, index): (usize, usize),
        parameter: &FormalParameter,
        call: &'a CallExpression<'a>,
    ) -> Option<Thing<'a>> {
        let given = call.arguments.get(index).and_then(Argument::as_expression);
        let given = given.filter(|given| !matches!(given, Expression::Identifier(id) if id.name == "undefined"));
        let Some(given) = given else {
            return parameter.initializer.is_none().then_some(Thing::Missing);
        };
        Some(match self.world.eval(At::new(self.module, &self.env), given) {
            Thing::Function(..) => Thing::Unknown(format!("callback:{module}:{index}")),
            found => found,
        })
    }

    fn effects(&mut self, target: &Target<'a>, call: &'a CallExpression<'a>) -> Rc<Vec<Effect>> {
        let span = target.function.span();
        let place = (target.module, span.start);
        if self.stops_at(place) {
            return Rc::default();
        }
        let (env, arguments) = self.bind(target.module, target.function.parameters(), call);
        let key = memo_key(target, &arguments);
        if let Some(known) = self.shared.memo.get(&key) {
            return known.clone();
        }
        if openers::ignored(self.world, &self.client) {
            return Rc::default();
        }
        self.shared.stack.push(place);
        let found = self.collect(target, env);
        self.shared.stack.pop();
        self.shared.memo.insert(key, found.clone());
        found
    }

    fn stops_at(&mut self, place: (usize, u32)) -> bool {
        let looks_up = self.world.looks_up(place.0);
        looks_up || self.shared.stack.len() >= MAX_DEPTH || self.shared.stack.contains(&place)
    }

    fn collect(&mut self, target: &Target<'a>, env: Env<'a>) -> Rc<Vec<Effect>> {
        let body = target.function.span();
        let scope = Scope {
            client: self.client.clone(),
            module: target.module,
            taint: Taint::of(self.world, (target.module, body), &[]),
            body,
        };
        let mut walk = Walk::new(&mut *self.world, &mut *self.shared, scope);
        walk.env = env;
        walk.function(target.function, true);
        match walk.sink {
            Sink::Collect(found) => Rc::new(found),
            Sink::Report { .. } => Rc::default(),
        }
    }
}
