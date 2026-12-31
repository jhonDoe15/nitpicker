use super::super::openers;
use super::super::report;
use super::super::things::{Callable, Env, Library, Thing};
use super::taint::Taint;
use super::{Effect, Sink, Walk, span_of};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, FormalParameters};
use oxc_span::GetSpan;
use std::collections::HashSet;
use std::rc::Rc;

const MAX_DEPTH: usize = 8;

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn helper(&mut self, call: &'a CallExpression<'a>, runs: bool) -> bool {
        if !runs || !self.active || self.taint.refers(call.span) {
            return false;
        }
        let Thing::Function(module, function, this) = self.world.eval(self.module, &call.callee, &self.env, 0) else {
            return false;
        };
        let effects = self.effects(module, function, this, call);
        if matches!(self.sink, Sink::Collect(_)) {
            for effect in effects.iter() {
                let mut effect = effect.clone();
                effect.exempt |= effect.writes && (self.in_catch || self.survives);
                self.record(effect);
            }
            return true;
        }
        let write = effects.iter().find(|effect| effect.writes && !effect.exempt);
        let read = || {
            let written = &self.written;
            effects
                .iter()
                .find(|effect| !effect.writes && written.contains(&effect.table.to_lowercase()))
        };
        let survives = self.in_catch || self.survives;
        let Some(effect) = write.filter(|_| !survives).or_else(read) else {
            return true;
        };
        let span = call.callee.span();
        let text = self.world.module(self.module).text;
        let name: String = text[span.start as usize..span.end as usize]
            .split_whitespace()
            .collect();
        let place = format!(
            "{}:{}",
            self.world.relative(effect.module),
            self.world.place(effect.module, effect.at).0
        );
        let found = report::Helper {
            name: &name,
            place: &place,
            writes: effect.writes,
            takes_options: self.client.library == Some(Library::Sequelize),
        };
        let message = report::helper(&found, self.handle.as_deref());
        self.add(call.span.start, message);
        true
    }

    fn bind(
        &mut self,
        module: usize,
        parameters: &'a FormalParameters<'a>,
        call: &'a CallExpression<'a>,
    ) -> (Env<'a>, String) {
        let mut env = Env::new();
        let mut key = String::new();
        for (index, parameter) in parameters.items.iter().enumerate() {
            let given = call.arguments.get(index).and_then(Argument::as_expression);
            let thing = given.map(|given| match self.world.eval(self.module, given, &self.env, 0) {
                Thing::Function(..) => Thing::Unknown(format!("callback:{module}:{index}")),
                found => found,
            });
            let BindingPattern::BindingIdentifier(id) = &parameter.pattern else {
                continue;
            };
            let thing = match thing {
                Some(thing) => Some(thing),
                None => parameter.initializer.is_none().then_some(Thing::Missing),
            };
            let Some(thing) = thing else { continue };
            let client = self
                .world
                .client_of(&thing)
                .map(|client| client.id.clone())
                .unwrap_or_default();
            key.push_str(&format!("{index}={client};"));
            if let Some(symbol) = id.symbol_id.get() {
                env.insert((module, symbol), thing);
            }
        }
        (env, key)
    }

    fn effects(
        &mut self,
        module: usize,
        function: Callable<'a>,
        this: Option<Rc<Thing<'a>>>,
        call: &'a CallExpression<'a>,
    ) -> Rc<Vec<Effect>> {
        let span = span_of(function);
        let place = (module, span.start);
        let looks_up = self.world.module(module).text.contains("AsyncLocalStorage");
        if looks_up || self.shared.stack.len() >= MAX_DEPTH || self.shared.stack.contains(&place) {
            return Rc::default();
        }
        let parameters = match function {
            Callable::Function(function) => &function.params,
            Callable::Arrow(arrow) => &arrow.params,
        };
        let (env, arguments) = self.bind(module, parameters, call);
        let receiver = match this.as_deref() {
            Some(Thing::Instance(at, class)) => format!("{at}:{}", class.span.start),
            _ => String::new(),
        };
        let key = format!("{module}:{}:{receiver}:{arguments}", span.start);
        if let Some(known) = self.shared.memo.get(&key) {
            return known.clone();
        }
        let taint = Taint::of(self.world, module, span, &[]);
        let client = self.client.clone();
        if openers::ignored(self.world, &client) {
            return Rc::default();
        }
        self.shared.stack.push(place);
        let mut walk = Walk {
            world: &mut *self.world,
            shared: &mut *self.shared,
            sink: Sink::Collect(Vec::new()),
            client,
            handle: None,
            module,
            env,
            taint,
            body: span,
            start: None,
            active: true,
            in_catch: false,
            survives: false,
            written: HashSet::new(),
            inlined: Vec::new(),
        };
        walk.function(function, true);
        let found = match walk.sink {
            Sink::Collect(found) => Rc::new(found),
            Sink::Report { .. } => Rc::default(),
        };
        self.shared.stack.pop();
        self.shared.memo.insert(key, found.clone());
        found
    }
}
