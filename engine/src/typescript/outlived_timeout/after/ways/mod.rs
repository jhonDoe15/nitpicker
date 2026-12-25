//! The ways out of a piece of code.
mod endings;
pub mod tests;

use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use oxc_ast::ast::Statement;
use tests::Known;

/// Variables made from variables made from an error.
const MAX_MADE: usize = 3;

/// The ways out of a piece of code, as far as its tests are known.
#[derive(Default, Debug)]
pub struct Exits<'w> {
    pub throws: bool,
    pub values: Vec<At<'w>>,
    /// The code after it runs, or the next turn of the loop.
    pub falls: bool,
    pub is_ended: bool,
    /// Which way it takes depends on what the error is.
    pub is_unsure: bool,
    breaks: bool,
}

impl<'w> Exits<'w> {
    fn join(&mut self, other: Exits<'w>) {
        self.throws |= other.throws;
        self.values.extend(other.values);
        self.falls |= other.falls;
        self.is_ended |= other.is_ended;
        self.is_unsure |= other.is_unsure;
        self.breaks |= other.breaks;
    }
}

fn falling<'w>() -> Exits<'w> {
    Exits {
        falls: true,
        ..Exits::default()
    }
}

impl<'w> World<'w> {
    /// The ways out of a block or an expression, when `error` was caught or a variable holds a known value.
    pub fn exits(&self, code: At<'w>, error: Option<Name<'w>>, known: Option<&Known<'w>>) -> Exits<'w> {
        let statements: &'w [Statement<'w>] = match code.kind() {
            AstKind::FunctionBody(it) => &it.statements,
            AstKind::BlockStatement(it) => &it.body,
            _ if code.kind().is_statement() => return self.exits_of(code, error, known),
            _ => return self.result(code),
        };
        self.exits_in(statements.iter().map(|statement| code.to(statement)), error, known)
    }

    /// The ways out of the statements that follow `inner` in `around`.
    pub fn exits_after(&self, around: At<'w>, inner: At<'w>) -> Option<Exits<'w>> {
        Some(self.exits_in(following(around, inner)?.into_iter(), None, None))
    }

    /// The same once `late` ended with a timeout. A test on nothing that `late` sets is about another failure.
    pub fn exits_after_late(&self, around: At<'w>, inner: At<'w>, late: At<'w>) -> Option<Exits<'w>> {
        let is_about = |statement: &At<'w>| match statement.kind() {
            AstKind::IfStatement(it) => self.is_from(statement.to(&it.test), &|name| is_set_in(name, late), (0, false)),
            _ => true,
        };
        Some(self.exits_in(following(around, inner)?.into_iter().filter(is_about), None, None))
    }

    pub fn exits_in(
        &self,
        statements: impl Iterator<Item = At<'w>>,
        error: Option<Name<'w>>,
        known: Option<&Known<'w>>,
    ) -> Exits<'w> {
        let mut found = falling();
        let mut is_common = known.is_some();
        for statement in statements.filter(|_| self.step(1)) {
            if !is_common && known.is_some_and(|known| is_unrelated(statement, known)) {
                continue;
            }
            let next = self.exits_of(statement, error, known);
            let falls = next.falls;
            let holds = known.and_then(|_| self.known_test(statement, known));
            found.falls = false;
            if holds.is_some() || !is_common {
                found.join(next);
            } else if !falls {
                found.values.extend(next.values);
            } else {
                found.falls = true;
            }
            if !falls {
                break;
            }
            is_common =
                known.is_some() && (is_common || holds == Some(true)) && !self.is_past_success(statement, holds);
        }
        found.falls &= !found.is_ended;
        found
    }

    /// Which way an `if` goes that tests the value of the timeout.
    fn known_test(&self, statement: At<'w>, known: Option<&Known<'w>>) -> Option<bool> {
        match statement.kind() {
            AstKind::IfStatement(it) => self.holds(statement.to(&it.test).bare(), None, known),
            _ => None,
        }
    }

    /// `if (result.ok) return ..;`: the code after it only runs when the work was late.
    fn is_past_success(&self, statement: At<'w>, holds: Option<bool>) -> bool {
        match statement.kind() {
            AstKind::IfStatement(it) if holds == Some(false) => {
                !self.exits(statement.to(&it.consequent), None, None).falls
            }
            _ => false,
        }
    }

    fn exits_of(&self, statement: At<'w>, error: Option<Name<'w>>, known: Option<&Known<'w>>) -> Exits<'w> {
        match statement.kind() {
            AstKind::ThrowStatement(_) => Exits {
                throws: true,
                ..Exits::default()
            },
            AstKind::ReturnStatement(it) => match &it.argument {
                Some(value) => self.result(statement.to(value).bare()),
                None => Exits {
                    values: vec![statement],
                    ..Exits::default()
                },
            },
            AstKind::BlockStatement(_) => self.exits(statement, error, known),
            AstKind::BreakStatement(_) => Exits {
                breaks: true,
                ..Exits::default()
            },
            AstKind::IfStatement(it) => {
                let test = statement.to(&it.test).bare();
                let holds = self.holds(test, error, known);
                let mut found = Exits::default();
                if holds != Some(false) {
                    found.join(self.exits(statement.to(&it.consequent), error, known));
                }
                if holds != Some(true) {
                    let other = it
                        .alternate
                        .as_ref()
                        .map(|other| self.exits(statement.to(other), error, known));
                    found.join(other.unwrap_or_else(falling));
                }
                found.is_unsure |=
                    holds.is_none() && error.is_some_and(|error| self.is_from(test, &|name| name == error, (0, true)));
                found
            }
            AstKind::TryStatement(it) => {
                let mut found = self.exits(statement.to(&*it.block), error, known);
                if let Some(last) = &it.finalizer {
                    found.is_ended |= self.exits(statement.to(&**last), error, known).is_ended;
                }
                found.throws &= it.handler.is_none();
                found.falls |= it.handler.is_some();
                found
            }
            AstKind::SwitchStatement(_) => Exits {
                is_unsure: true,
                falls: true,
                ..Exits::default()
            },
            _ => Exits {
                falls: true,
                is_ended: self.ends_process(statement),
                ..Exits::default()
            },
        }
    }

    /// Whether code reads a variable, or one that was made from it: `isFinal(describe(error))`. What another wait gives
    /// is only made from it with `through_waits`.
    fn is_from(
        &self,
        code: At<'w>,
        is_wanted: &dyn Fn(Name<'w>) -> bool,
        (depth, through_waits): (usize, bool),
    ) -> bool {
        code.names().into_iter().any(|name| {
            let made = match name.declaration().kind() {
                AstKind::VariableDeclarator(it) => it
                    .init
                    .as_ref()
                    .map(|init| name.declaration().to(init))
                    .filter(|init| through_waits || !matches!(init.bare().kind(), AstKind::AwaitExpression(_))),
                _ => None,
            };
            let kept = name.uses().into_iter().filter_map(kept_in_handler);
            is_wanted(name)
                || depth < MAX_MADE
                    && made
                        .into_iter()
                        .chain(kept)
                        .any(|made| self.is_from(made, is_wanted, (depth + 1, through_waits)))
        })
    }

    /// An expression that is returned.
    fn result(&self, value: At<'w>) -> Exits<'w> {
        let text = value.text();
        if text.starts_with("Promise.reject") {
            return Exits {
                throws: true,
                ..Exits::default()
            };
        }
        let mut found = Exits {
            is_ended: self.ends_process(value),
            ..Exits::default()
        };
        found.values.push(value);
        found
    }
}

/// What `last = error;` in a handler gives to a variable that was declared before.
fn kept_in_handler(used: At) -> Option<At> {
    let set = used.parent();
    let AstKind::AssignmentExpression(it) = set.kind() else {
        return None;
    };
    let is_handled = set.ancestors().take_while(|above| !above.is_function());
    let is_handled = is_handled
        .into_iter()
        .any(|above| matches!(above.kind(), AstKind::CatchClause(_)));
    (is_handled && set.to(&it.left).holds(used)).then(|| set.to(&it.right))
}

/// The statements that follow `inner` in `around`.
fn following<'w>(around: At<'w>, inner: At<'w>) -> Option<Vec<At<'w>>> {
    let statements: &'w [Statement<'w>] = match around.kind() {
        AstKind::FunctionBody(it) => &it.statements,
        AstKind::BlockStatement(it) => &it.body,
        AstKind::Program(it) => &it.body,
        _ => return None,
    };
    let all = statements.iter().map(|statement| around.to(statement));
    Some(all.filter(|at| at.span().start >= inner.span().end).collect())
}

/// Whether a piece of code sets a variable, or holds what it is made from.
fn is_set_in(name: Name, code: At) -> bool {
    let sets = |used: At| code.holds(used) && (name.is_mutated() || used.up().member().is_some());
    code.holds(name.declaration()) || name.uses().into_iter().any(sets)
}

/// An `if` about something else than the value of the timeout.
fn is_unrelated(statement: At, known: &Known) -> bool {
    matches!(statement.kind(), AstKind::IfStatement(it) if !statement.to(&it.test).reads(known.name))
}
