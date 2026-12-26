//! Following an exception through the `try` statements of a function.
use super::Follow;
use super::ways::Exits;
use crate::typescript::outlived_timeout::wait::State;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

impl<'w> Follow<'_, 'w> {
    /// An exception starts at this place.
    pub fn raised(&mut self, from: At<'w>) {
        let mut inner = from;
        for around in from.ancestors() {
            if around.is_function() {
                return self.ended(around, State::Throws);
            }
            if let AstKind::TryStatement(it) = around.kind() {
                self.after
                    .regions
                    .extend(it.finalizer.as_ref().map(|last| around.to(&**last)));
                if let Some(handler) = it.handler.as_ref().filter(|_| around.to(&*it.block) == inner) {
                    return self.caught(around, around.to(&**handler));
                }
            }
            inner = around;
        }
    }

    fn caught(&mut self, tried: At<'w>, clause: At<'w>) {
        let AstKind::CatchClause(it) = clause.kind() else {
            return;
        };
        let body = clause.to(&*it.body);
        self.after.regions.push(body);
        let error = it
            .param
            .as_ref()
            .and_then(|param| param.pattern.get_binding_identifier());
        let error = error.and_then(|error| clause.to(error).name());
        let exits = self.world.exits(body, error, None);
        self.leave(tried, &exits);
    }

    /// `promise.catch(handler)`.
    pub fn handled(&mut self, handler: At<'w>, call: At<'w>) {
        let function = match self.world.value(handler) {
            Value::Code(code) if code.is_function() => code,
            _ => return,
        };
        self.after.regions.push(function);
        let error = function.parameters().first().and_then(|parameter| parameter.bound());
        let exits = match function.body() {
            Some(body) => self.world.exits(body, error, None),
            None => return,
        };
        self.after.is_ended |= exits.is_ended;
        if exits.throws {
            self.settled(call, State::Throws);
        }
        for value in exits.values.iter().take(2) {
            self.settled(call, State::Gives(Some(*value)));
        }
        if exits.falls && !exits.is_ended {
            self.settled(call, State::Gives(None));
        }
    }

    /// The ways out of the code that handles a timeout, in the function of `at`.
    pub fn leave(&mut self, at: At<'w>, exits: &Exits<'w>) {
        self.after.is_ended |= exits.is_ended;
        let Some(function) = at.function() else { return };
        if exits.throws {
            self.raised(at);
        }
        for value in exits.values.iter().take(3) {
            let is_awaited = matches!(value.kind(), AstKind::AwaitExpression(_));
            if self.is_same_again(*value, function) {
                self.after.again = self.after.again.or((!exits.is_unsure).then_some(*value));
            } else if !is_awaited {
                self.ended(function, State::Gives(Some(*value)));
            }
        }
        if exits.falls && !exits.is_ended {
            self.falls(at, exits);
        }
    }

    /// Whether the code after `at` leads to the next turn of the loop, and does not leave it unless a test says so.
    fn reaches_next_turn(&self, at: At<'w>) -> bool {
        let mut inner = at;
        for above in at
            .ancestors()
            .take_while(|above| !above.is_function() && !above.is_loop())
        {
            if self.world.exits_after(above, inner).is_some_and(|next| !next.falls) {
                return false;
            }
            inner = above;
        }
        true
    }

    /// The code after `at` runs, or the next turn of the loop around it.
    fn falls(&mut self, at: At<'w>, exits: &Exits<'w>) {
        if let Some(around) = self
            .repeats(at)
            .filter(|_| !exits.is_unsure && self.reaches_next_turn(at))
        {
            self.after.again.get_or_insert(around);
        }
        let mut inner = at;
        for above in at.ancestors() {
            if above.is_function() {
                return;
            }
            if above.is_loop() {
                inner = above;
                continue;
            }
            let next = self.world.exits_after_late(above, inner, at);
            if let Some(next) = next {
                if next.throws && !next.falls {
                    return self.raised(above);
                }
                if let Some(function) = at.function() {
                    for value in next.values.iter().take(2).filter(|_| !next.falls) {
                        if self.world.plain(*value).is_some() {
                            self.ended(function, State::Gives(Some(*value)));
                        }
                    }
                }
                if !next.falls {
                    return;
                }
            }
            inner = above;
        }
    }
}
