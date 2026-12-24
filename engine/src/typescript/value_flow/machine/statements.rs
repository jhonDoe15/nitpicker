use super::{Env, Machine, Rules};
use crate::typescript::value_flow::{Function, Shape, Value};
use oxc_ast::ast::{BindingPattern, Declaration, ForStatementInit, ForStatementLeft, Statement, SwitchStatement};

fn joined<'a>(before: Env<'a>, mut after: Env<'a>) -> Env<'a> {
    for (key, value) in before {
        match after.remove(&key) {
            Some(found) => after.insert(key, value.either(found)),
            None => after.insert(key, value),
        };
    }
    after
}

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
                    self.env.insert((self.module, symbol), Value::shaped(shape));
                }
            }
            _ => {}
        }
    }

    fn branch(&mut self, statement: Option<&'a Statement<'a>>, start: &Env<'a>) -> (Env<'a>, bool) {
        self.env = start.clone();
        let exits = statement.is_some_and(|statement| self.statement(statement));
        (std::mem::take(&mut self.env), exits)
    }

    fn repeat(&mut self, body: &'a Statement<'a>) {
        let before = self.env.clone();
        self.statement(body);
        self.env = joined(before, std::mem::take(&mut self.env));
    }

    fn switch(&mut self, switch: &'a SwitchStatement<'a>) -> bool {
        let subject = self.evaluate(&switch.discriminant);
        let start = self.env.clone();
        let mut ends: Vec<Env<'a>> = Vec::new();
        for case in &switch.cases {
            self.env = start.clone();
            if let Some(test) = &case.test {
                let test = self.evaluate(test);
                self.rules.compare(true, &subject, &test);
            }
            if !self.statements(&case.consequent) {
                ends.push(std::mem::take(&mut self.env));
            }
        }
        let complete = switch.cases.iter().any(|case| case.test.is_none());
        if !complete {
            ends.push(start.clone());
        }
        let exits = ends.is_empty();
        self.env = ends.into_iter().reduce(joined).unwrap_or(start);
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
                self.evaluate(&found.test);
                let start = std::mem::take(&mut self.env);
                let (then, then_exits) = self.branch(Some(&found.consequent), &start);
                let (other, other_exits) = self.branch(found.alternate.as_ref(), &start);
                self.env = match (then_exits, other_exits) {
                    (true, false) => other,
                    (false, true) => then,
                    _ => joined(then, other),
                };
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
                let exits = self.statements(&found.block.body);
                let mut handled = exits;
                if let Some(handler) = &found.handler {
                    let after = self.env.clone();
                    handled = self.statements(&handler.body.body);
                    if handled {
                        self.env = after;
                    } else {
                        self.env = joined(after, std::mem::take(&mut self.env));
                    }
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
