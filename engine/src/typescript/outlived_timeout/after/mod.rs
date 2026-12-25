//! What happens in the code that waits, and in the code that called it, once the time is over.
mod again;
mod callers;
mod thrown;
mod ways;

use super::wait::{State, Wait};
use super::world::World;
use super::world::at::At;
use oxc_ast::AstKind;

/// How many functions up a timeout is followed.
const MAX_CALLERS: usize = 5;

/// A function that got something for the time it runs, such as a connection or a lock, and the call that gave it.
#[derive(Clone, Copy, Debug)]
pub struct Lent<'w> {
    pub call: At<'w>,
    pub callback: At<'w>,
}

#[derive(Default, Debug)]
pub struct After<'w> {
    /// Somebody learns that the work failed.
    pub is_told: bool,
    /// The process ends.
    pub is_ended: bool,
    /// The code that runs because of the timeout.
    pub regions: Vec<At<'w>>,
    /// The loop or the call that starts the same work again.
    pub again: Option<At<'w>>,
    pub lent: Vec<Lent<'w>>,
    /// What the helper that was asked about gives its caller.
    pub state: Option<State<'w>>,
}

pub struct Follow<'a, 'w> {
    world: &'a World<'w>,
    after: After<'w>,
    helper: Option<At<'w>>,
    /// The functions that are followed at the moment.
    open: Vec<At<'w>>,
    /// The functions that were followed, and whether they threw.
    seen: Vec<(At<'w>, bool)>,
    /// The function that a function of the project calls back, and the call to go back to.
    back: Vec<(At<'w>, At<'w>)>,
}

impl<'w> World<'w> {
    pub fn after(&self, wait: &Wait<'w>) -> After<'w> {
        self.follow(wait, None)
    }

    /// The same, up to where the helper ends.
    pub fn after_helper(&self, wait: &Wait<'w>, helper: At<'w>) -> After<'w> {
        self.follow(wait, Some(helper))
    }

    fn follow(&self, wait: &Wait<'w>, helper: Option<At<'w>>) -> After<'w> {
        let mut follow = Follow {
            world: self,
            after: After::default(),
            helper,
            open: Vec::new(),
            seen: Vec::new(),
            back: Vec::new(),
        };
        if wait.is_repeated {
            follow.after.again = Some(wait.at);
        }
        follow.settled(wait.at, wait.state);
        follow.after
    }
}

impl<'w> Follow<'_, 'w> {
    /// Follows a promise that ends in a state, from the expression that is the promise.
    fn settled(&mut self, promise: At<'w>, state: State<'w>) {
        if !self.world.step(1) {
            return;
        }
        let above = promise.up();
        match above.kind() {
            AstKind::AwaitExpression(_) => self.landed(above, state),
            AstKind::ReturnStatement(_) | AstKind::ArrowFunctionExpression(_) => self.returned(above, state),
            AstKind::VariableDeclarator(it) => {
                let name = it.id.get_binding_identifier().and_then(|name| above.to(name).name());
                let used = name.and_then(|name| name.uses().into_iter().find(|used| self.is_awaited(*used)));
                if let Some(used) = used {
                    self.settled(used, state);
                }
            }
            AstKind::ConditionalExpression(it) if above.to(&it.test).bare() != promise => self.settled(above, state),
            AstKind::LogicalExpression(_) => self.settled(above, state),
            AstKind::ArrayExpression(_) => self.gathered(above, state),
            AstKind::CallExpression(_) if above.callee() != Some(promise) => self.handed_over(above, state),
            _ => {
                let chained =
                    above.member().map(|(_, name)| (name, above.up())).filter(|(_, call)| call.callee() == Some(above));
                if let Some((name, call)) = chained {
                    self.chained(call, name, state);
                }
            }
        }
    }

    fn is_awaited(&self, used: At<'w>) -> bool {
        let above = used.up();
        matches!(above.kind(), AstKind::AwaitExpression(_) | AstKind::ReturnStatement(_)) || above.member().is_some()
    }

    fn returned(&mut self, end: At<'w>, state: State<'w>) {
        let function = if end.is_function() { Some(end) } else { end.function() };
        if matches!(end.kind(), AstKind::ReturnStatement(_)) && state == State::Throws && self.awaits_returned(end) {
            return self.raised(end);
        }
        if let Some(function) = function {
            self.ended(function, state);
        }
    }

    /// A promise that is returned without `await` is not caught by the `try` around it.
    fn awaits_returned(&self, end: At<'w>) -> bool {
        let AstKind::ReturnStatement(it) = end.kind() else { return false };
        it.argument.as_ref().is_some_and(|value| matches!(end.to(value).bare().kind(), AstKind::AwaitExpression(_)))
    }

    /// `Promise.all([promise])`.
    fn gathered(&mut self, list: At<'w>, state: State<'w>) {
        let call = list.up();
        if matches!(call.kind(), AstKind::CallExpression(_)) {
            self.handed_over(call, state);
        }
    }

    fn handed_over(&mut self, call: At<'w>, state: State<'w>) {
        match self.world.callee(call) {
            super::known::callee::Callee::Global(name) => match name.as_str() {
                "Promise.all" | "Promise.race" | "Promise.any" | "Promise.resolve" => self.settled(call, state),
                "Promise.allSettled" => self.repeated(call),
                _ => {}
            },
            _ => {
                if self.world.wait(call).is_some() {
                    self.settled(call, state);
                }
            }
        }
    }

    /// `promise.then(..)`, `promise.catch(..)` and `promise.finally(..)`.
    fn chained(&mut self, call: At<'w>, name: &str, state: State<'w>) {
        let handler = match (name, state) {
            ("catch", State::Throws) => call.argument(0),
            ("then", State::Throws) => call.argument(1),
            ("then", State::Gives(_)) => return self.then_given(call, state),
            ("finally", _) => {
                self.after.regions.extend(call.argument(0));
                return self.settled(call, state);
            }
            _ => None,
        };
        let Some(handler) = handler else { return self.settled(call, state) };
        self.handled(handler, call);
    }

    fn then_given(&mut self, call: At<'w>, state: State<'w>) {
        if let (Some(run), State::Gives(Some(value))) = (call.argument(0), state) {
            self.after.is_told |= self.world.is_failure(value);
            self.after.regions.push(run);
        }
    }

    /// The await ends: with an exception in the function around it, or with a value that the function tests.
    fn landed(&mut self, at: At<'w>, state: State<'w>) {
        match state {
            State::Throws => self.raised(at),
            State::Gives(value) => self.given(at, value),
        }
    }
}
