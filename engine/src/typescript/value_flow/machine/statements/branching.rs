//! `if` and `try`, which tell the rules where their arms start and end.
use super::Env;
use crate::typescript::value_flow::machine::{Machine, Rules};
use oxc_ast::ast::{IfStatement, Statement, TryStatement};
use oxc_span::{GetSpan, Span};

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn branch(&mut self, found: &'a IfStatement<'a>) -> bool {
        if let Some(truth) = self.known(&found.test) {
            let taken = if truth {
                Some(&found.consequent)
            } else {
                found.alternate.as_ref()
            };
            return taken.is_some_and(|taken| self.statement(taken));
        }
        self.begin(found);
        let (then, then_exits) = self.arm(Some(&found.consequent));
        if let Some(alternate) = &found.alternate {
            self.rules.arm(self.text(alternate.span()));
        }
        let (other, other_exits) = self.arm(found.alternate.as_ref());
        self.rules.merge();
        self.join(&match (then_exits, other_exits) {
            (true, false) => vec![other],
            (false, true) => vec![then],
            _ => vec![then, other],
        });
        then_exits && other_exits
    }

    fn arm(&mut self, statement: Option<&'a Statement<'a>>) -> (Env<'a>, bool) {
        let (changed, exits) = self.apart(|machine| statement.is_some_and(|one| machine.statement(one)));
        self.rules.close(exits);
        (changed, exits)
    }

    fn begin(&mut self, found: &'a IfStatement<'a>) {
        let test = self.evaluate(&found.test);
        let written = self.text(found.test.span());
        let end = found
            .alternate
            .as_ref()
            .map_or(found.consequent.span().end, |other| other.span().end);
        let arms = self.text(Span::new(found.consequent.span().start, end));
        self.rules.condition(&test, written, Some(arms));
        self.rules.open();
        self.rules.arm(self.text(found.consequent.span()));
    }

    pub(super) fn attempt(&mut self, found: &'a TryStatement<'a>) -> bool {
        self.rules.open();
        let exits = self.statements(&found.block.body);
        self.rules.close(false);
        let handled = self.handle(found).unwrap_or(exits);
        self.rules.merge();
        let finally = found
            .finalizer
            .as_ref()
            .is_some_and(|block| self.statements(&block.body));
        finally || (exits && handled)
    }

    /// Whether the handler of a `try` leaves, unless there is none.
    fn handle(&mut self, found: &'a TryStatement<'a>) -> Option<bool> {
        let handler = found.handler.as_ref()?;
        let written = self.text(handler.body.span);
        self.rules.caught(written);
        let (changed, exited) = self.apart(|machine| machine.statements(&handler.body.body));
        self.rules.close(exited);
        if !exited {
            self.join(&[Env::new(), changed]);
        }
        Some(exited)
    }
}
