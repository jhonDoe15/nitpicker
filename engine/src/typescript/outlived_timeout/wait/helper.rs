//! Functions of the project that wait for the work they are given.
use super::{State, Wait, Work};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use std::rc::Rc;

#[derive(Debug)]
pub struct Helper<'w> {
    parameter: At<'w>,
    path: Vec<String>,
    /// The work is a function that the helper calls, not a promise.
    is_started: bool,
    limit: Option<At<'w>>,
    state: State<'w>,
    regions: Vec<At<'w>>,
    is_repeated: bool,
}

impl<'w> World<'w> {
    pub fn helper(&self, function: At<'w>) -> Option<Rc<Helper<'w>>> {
        if let Some(known) = self.helpers.borrow().get(&function.key()) {
            return known.clone();
        }
        self.helpers.borrow_mut().insert(function.key(), None);
        let found = self.found_helper(function).map(Rc::new);
        self.helpers.borrow_mut().insert(function.key(), found.clone());
        found
    }

    fn found_helper(&self, function: At<'w>) -> Option<Helper<'w>> {
        let given = function.parameters();
        let is_place = |at: &At<'w>| matches!(at.kind(), AstKind::CallExpression(_) | AstKind::NewExpression(_));
        function.all().filter(|at| is_place(at) && self.step(1)).find_map(|at| {
            let wait = self.wait(at)?;
            let work = wait.works.iter().find(
                |work| matches!(&work.given, Some(Value::Parameter { parameter, .. }) if given.contains(parameter)),
            )?;
            let Some(Value::Parameter { parameter, path }) = work.given.clone() else {
                return None;
            };
            if undoes_late(parameter, at) {
                return None;
            }
            let is_started = matches!(work.site.kind(), AstKind::CallExpression(_));
            let after = self.after_helper(&wait, function);
            let regions = wait.regions.iter().chain(&after.regions).copied().collect();
            let is_repeated = after.again.is_some() || wait.is_repeated;
            let state = after.state.or(after.again.map(|_| State::Gives(None)))?;
            Some(Helper {
                parameter,
                path,
                is_started,
                limit: wait.limit,
                state,
                regions,
                is_repeated,
            })
        })
    }

    /// The wait that a call of a helper is.
    pub fn helped(&self, call: At<'w>) -> Option<Wait<'w>> {
        if !self.index.may_help(call.called()) && !self.is_default_import(call) {
            return None;
        }
        let Callee::Own(function) = self.callee(call) else {
            return None;
        };
        let helper = self.helper(function)?;
        let argument = self.argument_for(helper.parameter, &helper.path, call, function)?;
        let work = match self.value(argument) {
            Value::Code(run) if helper.is_started && run.is_function() => Work {
                kept: None,
                ..self.started(run)?
            },
            Value::Parameter { .. } if helper.is_started => Work {
                site: argument,
                body: None,
                kept: None,
                is_followed: false,
                given: Some(self.value(argument)),
            },
            _ if helper.is_started => return None,
            _ => self.work(argument)?,
        };
        let limit = helper
            .limit
            .and_then(|limit| self.passed(limit, call, function).or(Some(limit)));
        let mut regions = helper.regions.clone();
        regions.extend(self.called_back(&helper.regions, call, function));
        let (state, is_repeated) = (helper.state, helper.is_repeated);
        Some(Wait {
            at: call,
            works: vec![work],
            limit,
            state,
            regions,
            is_repeated,
        })
    }

    /// A default import has any name: the file it comes from is one of a helper.
    fn is_default_import(&self, call: At<'w>) -> bool {
        let declared = call
            .callee()
            .and_then(At::name)
            .map(super::super::world::at::Name::declaration);
        declared.is_some_and(|declared| match (declared.kind(), declared.parent().kind()) {
            (AstKind::ImportDefaultSpecifier(_), AstKind::ImportDeclaration(it)) => {
                let source = it.source.value.as_str().unwrap_or_default();
                let last = source
                    .rsplit('/')
                    .find(|part| !part.starts_with("index"))
                    .unwrap_or_default();
                self.index.may_help(last.split('.').next().unwrap_or_default())
            }
            _ => false,
        })
    }

    /// The functions of the caller that a helper runs when the time is over.
    fn called_back(&self, regions: &[At<'w>], call: At<'w>, function: At<'w>) -> Vec<At<'w>> {
        let callees = regions.iter().flat_map(|region| region.all()).filter_map(At::callee);
        let functions = callees.filter_map(|callee| match self.value(self.passed(callee, call, function)?) {
            Value::Code(code) if code.is_function() => Some(code),
            _ => None,
        });
        functions.collect()
    }

    /// The signal that a helper hands to the function it starts, as that function calls it.
    pub fn handed_signal(&self, work: &Work<'w>) -> bool {
        let Some(function) = work.body.or_else(|| work.site.function()) else {
            return false;
        };
        let Some(first) = function.parameters().first().copied() else {
            return false;
        };
        let call = function.up();
        let is_argument = call.arguments().contains(&function);
        let Callee::Own(helper) = (if is_argument {
            self.callee(call)
        } else {
            Callee::Unknown
        }) else {
            return false;
        };
        let signals = |inner: At<'w>| {
            inner
                .arguments()
                .into_iter()
                .next()
                .is_some_and(|passed| self.is_signal(passed))
        };
        let hands = helper
            .parameters()
            .into_iter()
            .any(|parameter| self.calls_of(helper, parameter).into_iter().any(signals));
        let used = |at: At<'w>| match self.value(at) {
            Value::Parameter { parameter, .. } => parameter == first,
            _ => false,
        };
        hands
            && function
                .all()
                .any(|at| matches!(at.kind(), AstKind::IdentifierReference(_)) && used(at))
    }

    pub fn is_signal(&self, at: At<'w>) -> bool {
        let is_controller = |at: At<'w>| self.thing(at).is_some_and(|thing| thing.lib == Lib::Controller);
        let text = at.text();
        match at.member() {
            Some((_, "signal")) => true,
            Some((_, name)) => name.ends_with("Signal"),
            None if at.is_name() => text == "signal" || text.ends_with("Signal") || is_controller(at),
            None => text.starts_with("AbortSignal."),
        }
    }
}

/// `work.then((value) => { if (isLate) undo(value); })` beside the wait: the helper takes care of what comes late.
fn undoes_late<'w>(parameter: At<'w>, wait: At<'w>) -> bool {
    parameter
        .bound()
        .into_iter()
        .flat_map(Name::uses)
        .filter(|used| !wait.holds(*used))
        .any(|used| {
            let chain = used.up().up();
            let handler = chain
                .argument(0)
                .filter(|run| chain.called() == "then" && run.is_function());
            handler.is_some_and(|handler| {
                let late = handler.parameters().first().and_then(|late| late.bound());
                let hands = |at: At<'w>| {
                    matches!(at.kind(), AstKind::CallExpression(_)) && late.is_some_and(|late| at.reads(late))
                };
                handler.all().any(hands)
            })
        })
}
