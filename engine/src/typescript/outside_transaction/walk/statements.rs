use super::Walk;
use crate::typescript::outside_transaction::things::Callable;
use oxc_ast::ast::{Expression, ForStatementInit, Statement, SwitchStatement, TryStatement};
use oxc_span::Span;

fn rolls_back(written: &str) -> bool {
    written.contains(".rollback(") || written.contains(".rollbackTransaction(")
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn function(&mut self, function: Callable<'a>, returns_run: bool) {
        if let Some(body) = function.body() {
            return self.statements(&body.statements);
        }
        if let Callable::Arrow(arrow) = function
            && let Some(value) = arrow.body.as_expression()
        {
            self.expression(value, returns_run);
        }
    }

    fn gives_up(&self, statement: &Statement) -> bool {
        match statement {
            Statement::ThrowStatement(_) => true,
            Statement::ExpressionStatement(found) => rolls_back(self.written_at(found.span)),
            Statement::ReturnStatement(found) => rolls_back(self.written_at(found.span)),
            _ => false,
        }
    }

    fn statements(&mut self, list: &'a [Statement<'a>]) {
        let last = list.iter().rposition(|statement| self.gives_up(statement));
        for (index, statement) in list.iter().enumerate() {
            let outer = self.survives;
            self.survives = last.is_some_and(|last| index < last);
            self.statement(statement);
            self.survives = outer;
        }
    }

    fn branch(&mut self, statement: &'a Statement<'a>) {
        let active = self.active;
        match statement {
            Statement::BlockStatement(block) => self.statements(&block.body),
            other => self.statement(other),
        }
        self.active = active;
    }

    fn excluded(&mut self, list: &'a [Statement<'a>], catches: bool) {
        let (active, in_catch) = (self.active, self.in_catch);
        self.in_catch |= catches;
        self.active &= self.start.is_none();
        self.statements(list);
        (self.active, self.in_catch) = (active, in_catch);
    }

    pub(super) fn value(&mut self, expression: Option<&'a Expression<'a>>, runs: bool) {
        if let Some(expression) = expression {
            self.expression(expression, runs);
        }
    }

    fn ends(&mut self, span: Span) {
        let written = self.written_at(span);
        if self.ends.as_ref().is_some_and(|ends| ends.is_match(written)) {
            self.active = false;
        }
    }

    fn statement(&mut self, statement: &'a Statement<'a>) {
        match statement {
            Statement::ExpressionStatement(_)
            | Statement::VariableDeclaration(_)
            | Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_) => self.simple(statement),
            Statement::ForOfStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_) => self.looped(statement),
            Statement::IfStatement(found) => {
                self.expression(&found.test, false);
                self.branch(&found.consequent);
                found.alternate.iter().for_each(|other| self.branch(other));
            }
            Statement::SwitchStatement(found) => self.switched(found),
            Statement::BlockStatement(found) => self.statements(&found.body),
            Statement::TryStatement(found) => self.tried(found),
            Statement::LabeledStatement(found) => self.statement(&found.body),
            _ => {}
        }
    }

    fn simple(&mut self, statement: &'a Statement<'a>) {
        match statement {
            Statement::ExpressionStatement(found) => {
                self.expression(&found.expression, false);
                self.ends(found.span);
            }
            Statement::VariableDeclaration(found) => {
                let values = found.declarations.iter().map(|declarator| declarator.init.as_ref());
                values.for_each(|value| self.value(value, false));
                self.ends(found.span);
            }
            Statement::ReturnStatement(found) => {
                self.value(found.argument.as_ref(), true);
                self.ends(found.span);
            }
            Statement::ThrowStatement(found) => self.expression(&found.argument, false),
            _ => {}
        }
    }

    fn looped(&mut self, statement: &'a Statement<'a>) {
        match statement {
            Statement::ForOfStatement(found) => {
                self.expression(&found.right, found.r#await);
                self.branch(&found.body);
            }
            Statement::ForInStatement(found) => self.branch(&found.body),
            Statement::ForStatement(found) => {
                self.initial(found.init.as_ref());
                self.value(found.test.as_ref(), false);
                self.branch(&found.body);
            }
            Statement::WhileStatement(found) => {
                self.expression(&found.test, false);
                self.branch(&found.body);
            }
            Statement::DoWhileStatement(found) => {
                self.branch(&found.body);
                self.expression(&found.test, false);
            }
            _ => {}
        }
    }

    fn initial(&mut self, init: Option<&'a ForStatementInit<'a>>) {
        let Some(ForStatementInit::VariableDeclaration(init)) = init else {
            return;
        };
        let values = init.declarations.iter().map(|declarator| declarator.init.as_ref());
        values.for_each(|value| self.value(value, false));
    }

    fn switched(&mut self, found: &'a SwitchStatement<'a>) {
        self.expression(&found.discriminant, false);
        for case in &found.cases {
            let active = self.active;
            self.statements(&case.consequent);
            self.active = active;
        }
    }

    fn tried(&mut self, found: &'a TryStatement<'a>) {
        self.statements(&found.block.body);
        if let Some(handler) = &found.handler {
            self.excluded(&handler.body.body, true);
        }
        if let Some(finalizer) = &found.finalizer {
            self.excluded(&finalizer.body, false);
        }
    }
}
