mod env;

use super::{Machine, Rules};
use crate::typescript::value_flow::{Function, Shape, Value};
pub(super) use env::{Env, Journal};
use oxc_ast::ast::{BindingPattern, Declaration, ForStatementInit, ForStatementLeft, Statement, SwitchStatement};
use oxc_span::GetSpan;

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn statements(&mut self, statements: &'a [Statement<'a>]) -> bool {
        statements.iter().any(|statement| self.statement(statement))
    }

    fn declaration(&mut self, declaration: &'a Declaration<'a>) {
        match declaration {
            Declaration::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    let value = declarator
                        .init
                        .as_ref()
                        .map_or_else(Value::plain, |init| self.evaluate(init));
                    self.bind(&declarator.id, value);
                }
            }
            Declaration::FunctionDeclaration(function) => {
                if let Some(symbol) = function.id.as_ref().and_then(|id| id.symbol_id.get()) {
                    let shape = Shape::Function(self.module, Function::Declared(function), None);
                    self.set((self.module, symbol), Value::shaped(shape));
                }
            }
            _ => {}
        }
    }

    fn switch(&mut self, switch: &'a SwitchStatement<'a>) -> bool {
        let subject = self.evaluate(&switch.discriminant);
        let mut ends: Vec<Env<'a>> = Vec::new();
        for case in &switch.cases {
            let (changed, exits) = self.apart(|machine| {
                if let Some(test) = &case.test {
                    let test = machine.evaluate(test);
                    machine.rules.compare(true, &subject, &test);
                }
                machine.statements(&case.consequent)
            });
            if !exits {
                ends.push(changed);
            }
        }
        let complete = switch.cases.iter().any(|case| case.test.is_none());
        if !complete {
            ends.push(Env::new());
        }
        let exits = ends.is_empty();
        self.join(&ends);
        exits
    }

    fn left(&mut self, left: &'a ForStatementLeft<'a>, value: Value<'a>) {
        if let ForStatementLeft::VariableDeclaration(variables) = left
            && let Some(declarator) = variables.declarations.first()
        {
            let pattern: &'a BindingPattern<'a> = &declarator.id;
            self.bind(pattern, value);
        }
    }

    fn statement(&mut self, statement: &'a Statement<'a>) -> bool {
        self.steps += 1;
        if self.spent() {
            return true;
        }
        match statement {
            Statement::BlockStatement(block) => return self.statements(&block.body),
            Statement::ExpressionStatement(found) => {
                self.evaluate(&found.expression);
            }
            Statement::ReturnStatement(found) => {
                let value = found.argument.as_ref().map(|argument| self.evaluate(argument));
                if let (Some(value), Some(returns)) = (value, self.returns.last_mut()) {
                    returns.push(value);
                }
                return true;
            }
            Statement::ThrowStatement(found) => {
                self.evaluate(&found.argument);
                return true;
            }
            Statement::IfStatement(found) => {
                if let Some(truth) = self.known(&found.test) {
                    let taken = if truth {
                        Some(&found.consequent)
                    } else {
                        found.alternate.as_ref()
                    };
                    return taken.is_some_and(|taken| self.statement(taken));
                }
                let test = self.evaluate(&found.test);
                let written = self.text(found.test.span());
                let end = found
                    .alternate
                    .as_ref()
                    .map_or(found.consequent.span().end, |other| other.span().end);
                let arms = self.text(oxc_span::Span::new(found.consequent.span().start, end));
                self.rules.condition(&test, written, Some(arms));
                self.rules.open();
                self.rules.arm(self.text(found.consequent.span()));
                let (then, then_exits) = self.apart(|machine| machine.statement(&found.consequent));
                self.rules.close(then_exits);
                if let Some(alternate) = &found.alternate {
                    self.rules.arm(self.text(alternate.span()));
                }
                let (other, other_exits) = self.apart(|machine| {
                    let alternate = found.alternate.as_ref();
                    alternate.is_some_and(|alternate| machine.statement(alternate))
                });
                self.rules.close(other_exits);
                self.rules.merge();
                self.join(&match (then_exits, other_exits) {
                    (true, false) => vec![other],
                    (false, true) => vec![then],
                    _ => vec![then, other],
                });
                return then_exits && other_exits;
            }
            Statement::SwitchStatement(found) => return self.switch(found),
            Statement::ForOfStatement(found) => {
                let element = self.evaluate(&found.right).element();
                self.left(&found.left, element);
                self.repeat(&found.body);
            }
            Statement::ForInStatement(found) => {
                self.evaluate(&found.right);
                self.left(&found.left, Value::plain());
                self.repeat(&found.body);
            }
            Statement::ForStatement(found) => {
                match &found.init {
                    Some(ForStatementInit::VariableDeclaration(variables)) => {
                        for declarator in &variables.declarations {
                            let value = declarator.init.as_ref().map(|init| self.evaluate(init));
                            self.bind(&declarator.id, value.unwrap_or_default());
                        }
                    }
                    Some(init) => {
                        init.as_expression().map(|init| self.evaluate(init));
                    }
                    None => {}
                }
                found.test.as_ref().map(|test| self.evaluate(test));
                self.repeat(&found.body);
            }
            Statement::WhileStatement(found) => {
                self.evaluate(&found.test);
                self.repeat(&found.body);
            }
            Statement::DoWhileStatement(found) => {
                self.repeat(&found.body);
                self.evaluate(&found.test);
            }
            Statement::TryStatement(found) => {
                self.rules.open();
                let exits = self.statements(&found.block.body);
                let mut handled = exits;
                if let Some(handler) = &found.handler {
                    self.rules.close(false);
                    let written = self.text(handler.body.span);
                    self.rules.caught(written);
                    let (changed, exited) = self.apart(|machine| machine.statements(&handler.body.body));
                    self.rules.close(exited);
                    self.rules.merge();
                    handled = exited;
                    if !handled {
                        self.join(&[Env::new(), changed]);
                    }
                }
                if found.handler.is_none() {
                    self.rules.close(false);
                    self.rules.merge();
                }
                let finally = found
                    .finalizer
                    .as_ref()
                    .is_some_and(|block| self.statements(&block.body));
                return finally || (exits && handled);
            }
            Statement::LabeledStatement(found) => return self.statement(&found.body),
            other => {
                if let Some(declaration) = other.as_declaration() {
                    self.declaration(declaration);
                }
            }
        }
        false
    }
}
