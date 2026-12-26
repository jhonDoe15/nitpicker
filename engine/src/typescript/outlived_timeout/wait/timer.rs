//! Promises that settle once some time is over.
use super::State;
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

const SLEEPS: [&str; 3] = ["delay", "sleep-promise", "timers/promises"];

#[derive(Clone, Debug)]
pub struct Timer<'w> {
    pub limit: Option<At<'w>>,
    pub state: State<'w>,
    pub regions: Vec<At<'w>>,
}

/// The functions that settle a promise, from `new Promise((resolve, reject) => ..)`.
pub struct Settlers<'w> {
    pub executor: At<'w>,
    pub resolve: Option<Name<'w>>,
    pub reject: Option<Name<'w>>,
}

impl<'w> Settlers<'w> {
    pub fn of(made: At<'w>) -> Option<Settlers<'w>> {
        let executor = made.argument(0).filter(|executor| executor.is_function())?;
        let mut names = executor.parameters().into_iter().map(At::bound);
        Some(Settlers {
            executor,
            resolve: names.next().flatten(),
            reject: names.next().flatten(),
        })
    }

    /// How a piece of code settles the promise: `reject(..)`, `resolve(value)`, or one of the two handed on.
    pub fn settles(&self, code: At<'w>) -> Option<State<'w>> {
        let used = |name: Option<Name<'w>>| name?.uses().into_iter().find(|used| code.holds(*used));
        if used(self.reject).is_some() {
            return Some(State::Throws);
        }
        let resolved = used(self.resolve)?;
        let call = resolved.up();
        Some(State::Gives(
            (call.callee() == Some(resolved)).then(|| call.argument(0)).flatten(),
        ))
    }

    /// The timers in the executor that settle the promise.
    pub fn timers(&self) -> Vec<Timer<'w>> {
        let mut found = Vec::new();
        for call in self
            .executor
            .all()
            .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)))
        {
            let (state, limit) = match call.called() {
                "setTimeout" => (call.argument(0).and_then(|run| self.settled_by(run)), call.argument(1)),
                "addEventListener" if call.argument(0).is_some_and(|event| event.text().contains("abort")) => {
                    (call.argument(1).and_then(|run| self.settled_by(run)), None)
                }
                _ => continue,
            };
            let run = call.argument(usize::from(limit.is_none()));
            if let Some(state) = state.filter(|_| !run.is_some_and(|run| self.starts_work(run))) {
                found.push(Timer {
                    limit,
                    state,
                    regions: run.filter(|run| run.is_function()).into_iter().collect(),
                });
            }
        }
        found
    }

    /// `setTimeout(() => work().then(resolve, reject), ms)`: a delay before the work, after which nobody gives up.
    fn starts_work(&self, run: At<'w>) -> bool {
        let Some(resolve) = self.resolve else { return false };
        let is_awaited = |given: At<'w>| match given.kind() {
            AstKind::AwaitExpression(_) => true,
            _ => given.name().is_some_and(|name| {
                let declared = name.declaration();
                run.holds(declared)
                    && matches!(declared.kind(), AstKind::VariableDeclarator(it)
                    if matches!(
                        &it.init,
                        Some(init) if matches!(declared.to(init).bare().kind(), AstKind::AwaitExpression(_))
                    ))
            }),
        };
        resolve
            .uses()
            .into_iter()
            .filter(|used| run.is_function() && run.holds(*used))
            .any(|used| {
                let call = used.up();
                if call.callee() == Some(used) {
                    call.argument(0).is_some_and(is_awaited)
                } else {
                    call.called() == "then"
                }
            })
    }

    fn settled_by(&self, run: At<'w>) -> Option<State<'w>> {
        self.settles(run)
    }

    /// Whether nothing but timers settles the promise.
    fn is_only_timed(&self, timers: &[Timer<'w>]) -> bool {
        let uses = [self.resolve, self.reject].into_iter().flatten().flat_map(Name::uses);
        let mut others = uses.filter(|used| {
            let is_timed = |timer: &Timer<'w>| timer.regions.iter().any(|region| region.holds(*used));
            !timers.iter().any(is_timed) && !matches!(used.up().called(), "setTimeout" | "addEventListener")
        });
        others.next().is_none()
    }
}

impl<'w> World<'w> {
    pub fn timer(&self, at: At<'w>) -> Option<Timer<'w>> {
        let Value::Code(code) = self.value(at) else { return None };
        if !self.step(1) {
            return None;
        }
        match code.kind() {
            AstKind::NewExpression(it) if it.callee.is_specific_id("Promise") => {
                let settlers = Settlers::of(code)?;
                let timers = settlers.timers();
                let only = settlers.is_only_timed(&timers);
                timers.into_iter().next().filter(|_| only)
            }
            AstKind::CallExpression(_) => self.chained(code).or_else(|| self.made_timer(code)),
            _ => None,
        }
    }

    /// `sleep(ms).then(() => 'late')`.
    fn chained(&self, call: At<'w>) -> Option<Timer<'w>> {
        let (object, name) = call.callee()?.member()?;
        let timer = matches!(name, "then" | "catch" | "finally")
            .then(|| self.timer(object))
            .flatten()?;
        let run = call.argument(0).filter(|_| name == "then")?;
        let Value::Code(function) = self.value(run) else {
            return None;
        };
        let throws = function.own().any(|at| matches!(at.kind(), AstKind::ThrowStatement(_)))
            || Self::returned(function)
                .iter()
                .any(|value| value.text().starts_with("Promise.reject"));
        let given = Self::returned(function).into_iter().next();
        Some(Timer {
            state: if throws { State::Throws } else { State::Gives(given) },
            regions: vec![function],
            ..timer
        })
    }

    fn made_timer(&self, call: At<'w>) -> Option<Timer<'w>> {
        match self.callee(call) {
            Callee::Package { package, path } => {
                let package = package.trim_start_matches("node:");
                let is_sleep = SLEEPS.contains(&package) && matches!(path.as_str(), "default" | "setTimeout" | "");
                let state = State::Gives(call.argument(1));
                is_sleep.then(|| Timer {
                    limit: call.argument(0),
                    state,
                    regions: Vec::new(),
                })
            }
            Callee::Global(name) if name == "Bun.sleep" => Some(Timer {
                limit: call.argument(0),
                state: State::Gives(None),
                regions: Vec::new(),
            }),
            Callee::Own(function) => {
                let timer = self.timer_of(function)?;
                let limit = timer
                    .limit
                    .map(|limit| self.passed(limit, call, function).unwrap_or(limit));
                Some(Timer { limit, ..timer })
            }
            _ => None,
        }
    }

    /// The timer that a function returns, or waits for before it returns or throws.
    fn timer_of(&self, function: At<'w>) -> Option<Timer<'w>> {
        if let Some(known) = self.timers.borrow().get(&function.key()) {
            return known.clone();
        }
        self.timers.borrow_mut().insert(function.key(), None);
        let found = self.found_timer(function);
        self.timers.borrow_mut().insert(function.key(), found.clone());
        found
    }

    fn found_timer(&self, function: At<'w>) -> Option<Timer<'w>> {
        if function.span().size() > 1_500 {
            return None;
        }
        let returned = Self::returned(function);
        if let Some(timer) = returned.iter().find_map(|value| self.timer(*value)) {
            return Some(timer);
        }
        let mut waits = function.own().filter_map(|at| match at.kind() {
            AstKind::AwaitExpression(it) => Some(at.to(&it.argument)),
            _ => None,
        });
        let timer = waits
            .next()
            .and_then(|first| self.timer(first))
            .filter(|_| waits.next().is_none())?;
        let throws = function.own().any(|at| matches!(at.kind(), AstKind::ThrowStatement(_)));
        let state = if throws {
            State::Throws
        } else {
            State::Gives(returned.first().copied())
        };
        Some(Timer { state, ..timer })
    }
}
