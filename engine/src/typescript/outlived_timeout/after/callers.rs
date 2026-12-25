//! From the end of a function to the code that called it, and what a value means to that code.
use super::ways::tests::Known;
use super::{Follow, Lent, MAX_CALLERS};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::wait::State;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;

/// Functions that run code at some other time, where nobody learns how it ended.
const LATER: [&str; 12] = [
    "setTimeout",
    "setInterval",
    "setImmediate",
    "nextTick",
    "on",
    "once",
    "addEventListener",
    "addListener",
    "subscribe",
    "schedule",
    "waitUntil",
    "after",
];
const RETRIES: [(&str, &str); 6] = [
    ("p-retry", "default"),
    ("async-retry", "default"),
    ("exponential-backoff", "backOff"),
    ("ts-retry-promise", "retry"),
    ("ts-retry", "retryAsync"),
    ("@lifeomic/attempt", "retry"),
];

impl<'w> Follow<'_, 'w> {
    /// A function ends in a state.
    pub fn ended(&mut self, function: At<'w>, state: State<'w>) {
        if self.helper == Some(function) {
            self.after.state.get_or_insert(state);
            return;
        }
        if let State::Gives(Some(value)) = state {
            self.after.is_told |= self.world.is_failure(value);
        }
        if self.open.contains(&function) || !self.world.step(1) {
            return;
        }
        if self.open.len() >= MAX_CALLERS {
            self.after.is_told |= state == State::Throws;
            return;
        }
        let way = (function, state == State::Throws);
        if self.back.is_empty() && self.seen.contains(&way) {
            return;
        }
        self.seen.push(way);
        self.open.push(function);
        self.go_up(function, state);
        self.open.pop();
    }

    fn go_up(&mut self, function: At<'w>, state: State<'w>) {
        if let Some((_, call)) = self.back.iter().rev().find(|(lender, _)| *lender == function).copied() {
            return self.settled(call, state);
        }
        let above = function.up();
        let is_call = matches!(above.kind(), AstKind::CallExpression(_));
        if is_call && above.callee() == Some(function) {
            return self.settled(above, state);
        }
        if is_call {
            return self.called_back(function, above, state);
        }
        if matches!(above.kind(), AstKind::NewExpression(_)) {
            return;
        }
        let users = self.world.users(function);
        self.after.is_told |= (users.calls.is_empty() || users.has_others) && state == State::Throws;
        for call in &users.calls {
            self.settled(*call, state);
        }
    }

    /// A function that was handed to a call ends.
    fn called_back(&mut self, function: At<'w>, call: At<'w>, state: State<'w>) {
        match self.world.callee(call) {
            Callee::Global(name) if name == "process.on" || name == "process.once" => self.after.is_ended = true,
            _ if LATER.contains(&call.called()) => {}
            Callee::Own(lender) => {
                let index = call.arguments().iter().position(|argument| *argument == function);
                let given = index.and_then(|index| lender.parameters().get(index).copied());
                let inner = given.map(|given| self.world.calls_of(lender, given)).unwrap_or_default();
                if inner.is_empty() {
                    self.after.is_told |= state == State::Throws;
                }
                self.back.push((lender, call));
                for inner in inner.into_iter().take(3) {
                    self.after.lent.push(Lent { call: inner, callback: function });
                    self.settled(inner, state);
                }
                self.back.pop();
            }
            Callee::Package { package, path } if RETRIES.contains(&(package.as_str(), path.as_str())) => {
                if self.tries_again(call) && state == State::Throws {
                    self.after.again.get_or_insert(call);
                }
                self.settled(call, state);
            }
            Callee::Method { thing, .. } if thing.lib != Lib::Own => {
                self.after.lent.push(Lent { call, callback: function });
                self.settled(call, state);
            }
            _ if matches!(call.called(), "then" | "catch" | "finally" | "map") => self.settled(call, state),
            _ => {
                let is_dropped = matches!(call.up().kind(), AstKind::ExpressionStatement(_));
                self.after.is_told |= is_dropped && state == State::Throws;
                self.settled(call, state);
            }
        }
    }

    /// Whether the options of a retry package allow a second try, and no function of the project decides about it.
    fn tries_again(&self, call: At<'w>) -> bool {
        let Some(options) = call.argument(1).and_then(|options| self.world.object(options)) else {
            return call.argument(1).is_none();
        };
        let property = |name: &str| self.world.property(options, name);
        let tries = ["retries", "numOfAttempts", "maxTry", "maxAttempts"].iter().find_map(|name| property(name));
        let is_single = tries.and_then(|tries| self.world.number(tries)).is_some_and(|tries| tries < 1.0);
        !is_single && ["shouldRetry", "retry", "retryIf", "handleError"].iter().all(|name| property(name).is_none())
    }

    /// The await gives a value after the timeout: the test on it decides what runs.
    pub fn given(&mut self, at: At<'w>, value: Option<At<'w>>) {
        let above = at.up();
        match above.kind() {
            AstKind::ReturnStatement(_) => return self.returned(above, State::Gives(value)),
            AstKind::VariableDeclarator(_) => {}
            _ => return,
        }
        let AstKind::VariableDeclarator(it) = above.kind() else { return };
        let name = it.id.get_binding_identifier().and_then(|name| above.to(name).name());
        let (Some(name), Some(value)) = (name, value) else { return };
        let known = Known { name, value };
        let statement = above.parent();
        let around = statement.parent();
        let rest = statements(around).into_iter().filter(|next| next.span().start >= statement.span().end);
        let exits = self.world.exits_in(rest, None, Some(&known));
        let is_same = |end: &At<'w>| end.name() == Some(name);
        if exits.falls && exits.values.is_empty() && !exits.throws {
            return self.repeated(at);
        }
        let mut exits = exits;
        if exits.values.iter().any(is_same)
            && let Some(function) = at.function()
        {
            exits.values.retain(|end| !is_same(end));
            self.ended(function, State::Gives(Some(value)));
        }
        self.leave(at, &exits);
    }
}

fn statements(around: At) -> Vec<At> {
    match around.kind() {
        AstKind::FunctionBody(it) => it.statements.iter().map(|statement| around.to(statement)).collect(),
        AstKind::BlockStatement(it) => it.body.iter().map(|statement| around.to(statement)).collect(),
        _ => Vec::new(),
    }
}
