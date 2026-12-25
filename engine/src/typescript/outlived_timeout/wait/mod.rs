//! Places where code waits for work only for some time.
mod arms;
pub mod helper;
mod passed;
pub mod timer;
mod written;

use super::known::callee::Callee;
use super::world::World;
use super::world::at::{At, Name};
use super::world::names::Value;
use oxc_ast::AstKind;

/// What a wait does once its time is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State<'w> {
    Throws,
    /// It ends with this value, or with one that is not shown.
    Gives(Option<At<'w>>),
}

/// One piece of work that is waited for.
#[derive(Clone, Debug)]
pub struct Work<'w> {
    /// The call that starts it.
    pub site: At<'w>,
    /// The function that holds its code, when that is written next to the wait.
    pub body: Option<At<'w>>,
    /// The variable that keeps the work while it runs.
    pub kept: Option<Name<'w>>,
    /// Something is chained to the work itself, such as `work.finally(release)`.
    pub is_followed: bool,
    /// The work comes from a parameter of the function that waits.
    pub given: Option<Value<'w>>,
}

#[derive(Clone, Debug)]
pub struct Wait<'w> {
    pub at: At<'w>,
    pub works: Vec<Work<'w>>,
    pub limit: Option<At<'w>>,
    pub state: State<'w>,
    /// The code that runs when the time is over, in the wait itself and in its helper.
    pub regions: Vec<At<'w>>,
    /// The helper starts the work again after a timeout.
    pub is_repeated: bool,
}

/// The promise at the start of `work.then(..).finally(..)`, and whether anything follows it.
fn root(at: At) -> (At, bool) {
    let (mut found, mut is_followed) = (at.bare(), false);
    while let Some((object, name)) = found.callee().and_then(At::member) {
        if !matches!(name, "then" | "catch" | "finally") {
            break;
        }
        is_followed |= name != "catch";
        found = object;
    }
    (found, is_followed)
}

pub fn names_package(text: &str) -> bool {
    ["p-timeout", "promise-timeout"].iter().any(|name| text.contains(name))
}

impl<'w> World<'w> {
    /// The work that a promise stands for, when `at` starts it where the engine sees it.
    pub fn work(&self, at: At<'w>) -> Option<Work<'w>> {
        let (start, is_followed) = root(at);
        if let Some(name) = start.name() {
            if let Value::Parameter { .. } = self.value(start) {
                let given = Some(self.value(start));
                return Some(Work {
                    site: start,
                    body: None,
                    kept: None,
                    is_followed,
                    given,
                });
            }
            let declared = name.declaration();
            let AstKind::VariableDeclarator(it) = declared.kind() else {
                return None;
            };
            let init = it
                .init
                .as_ref()
                .map(|init| declared.to(init))
                .filter(|_| !name.is_mutated())?;
            let found = self.work(init)?;
            return Some(Work {
                kept: Some(name),
                is_followed: found.is_followed || is_followed,
                ..found
            });
        }
        let is_call = matches!(
            start.kind(),
            AstKind::CallExpression(_) | AstKind::TaggedTemplateExpression(_)
        );
        if !is_call || !self.step(1) {
            return None;
        }
        let plain = Work {
            site: start,
            body: None,
            kept: None,
            is_followed,
            given: None,
        };
        match self.callee(start) {
            Callee::Parameter { parameter, path } => Some(Work {
                given: Some(Value::Parameter { parameter, path }),
                ..plain
            }),
            Callee::Own(function) if self.is_beside(function, start) => Some(Work {
                body: Some(function),
                ..plain
            }),
            _ => Some(plain),
        }
    }

    /// A function that is called where it is written, or declared in the function that calls it.
    fn is_beside(&self, function: At<'w>, call: At<'w>) -> bool {
        let is_in_place = call.callee().is_some_and(|callee| callee == function);
        is_in_place || function.function().is_some_and(|around| around.holds(call))
    }

    /// The work that a function starts when a helper calls it.
    fn started(&self, function: At<'w>) -> Option<Work<'w>> {
        let mut calls = self.returned(function).into_iter().map(At::awaited);
        let (only, more) = (calls.next(), calls.next());
        let is_single = more.is_none()
            && function
                .own()
                .filter(|at| matches!(at.kind(), AstKind::AwaitExpression(_)))
                .count()
                < 2;
        let written = function.body().is_some_and(|body| match body.kind() {
            AstKind::FunctionBody(it) => it.statements.len() == 1,
            _ => true,
        });
        if let Some(work) = only.filter(|_| is_single && written).and_then(|only| self.work(only)) {
            return Some(work);
        }
        Some(Work {
            site: function,
            body: Some(function),
            kept: None,
            is_followed: false,
            given: None,
        })
    }

    /// The wait that an expression is, if it is one.
    pub fn wait(&self, at: At<'w>) -> Option<Wait<'w>> {
        match at.kind() {
            AstKind::NewExpression(it) if it.callee.is_specific_id("Promise") => self.written_wait(at),
            AstKind::CallExpression(_) if at.called() == "race" => self.race(at),
            AstKind::CallExpression(_) => self.package_wait(at).or_else(|| self.helped(at)),
            _ => None,
        }
    }

    /// `pTimeout(work, { milliseconds })`.
    fn package_wait(&self, at: At<'w>) -> Option<Wait<'w>> {
        if !at.file.names_package || !at.callee()?.is_name() || at.arguments().len() < 2 {
            return None;
        }
        let (package, path) = self.package(at.callee()?)?;
        let is_known = matches!(
            (package.as_str(), path.as_str()),
            ("p-timeout", "default") | ("promise-timeout", "timeout") | ("p-timeout", "")
        );
        let options = at.argument(1).filter(|_| is_known)?;
        let shown = self.object(options);
        let limit = shown.map_or(Some(options), |shown| self.property(shown, "milliseconds"));
        let is_quiet = |shown: At<'w>| {
            self.property(shown, "fallback").is_some()
                || self
                    .property(shown, "message")
                    .is_some_and(|message| message.text() == "false")
        };
        let state = if shown.is_some_and(is_quiet) {
            State::Gives(None)
        } else {
            State::Throws
        };
        let works = vec![self.work(at.argument(0)?)?];
        Some(Wait {
            at,
            works,
            limit,
            state,
            regions: Vec::new(),
            is_repeated: false,
        })
    }
}

/// The work that a known object of a wait comes from: the connection of `await withTimeout(pool.connect(), ms)`.
pub fn operand<'w>(world: &World<'w>, call: At<'w>) -> Option<At<'w>> {
    let wait = world.wait(call)?;
    let [work] = wait.works.as_slice() else { return None };
    (work.given.is_none() && work.body.is_none() && work.site != call).then_some(work.site)
}
