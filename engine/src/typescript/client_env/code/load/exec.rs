//! The statements that run, as far as that is certain.
use super::eval::{Eval, MAX_DEPTH};
use super::values::{Cause, Evaluated, State, Thrown, Val};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Declaration, FormalParameters, Statement, VariableDeclaration};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

enum Flow {
    Next,
    Returned(Val),
    /// Whether the code goes on depends on something else.
    Unsure,
}

impl<'m, 'b> Eval<'m, 'b> {
    fn declared(&mut self, declaration: &'b VariableDeclaration<'b>, server: &HashSet<SymbolId>) -> Result<(), Thrown> {
        for each in &declaration.declarations {
            let ids = each.id.get_binding_identifiers();
            if ids.iter().any(|id| id.symbol_id.get().is_some_and(|symbol| server.contains(&symbol))) {
                continue;
            }
            let Some(init) = &each.init else { continue };
            let value = self.value(init)?;
            if let BindingPattern::BindingIdentifier(id) = &each.id
                && let Some(symbol) = id.symbol_id.get()
            {
                let mutated = self.module.semantic.scoping().symbol_is_mutated(symbol);
                self.locals.insert(symbol, if mutated { Val::unknown() } else { value });
            }
        }
        Ok(())
    }

    fn leaves(&self, span: Span) -> bool {
        self.module.within(span).any(|(_, kind)| matches!(kind, AstKind::ReturnStatement(_)))
    }

    fn statement(&mut self, statement: &'b Statement<'b>, server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        match statement {
            Statement::VariableDeclaration(declaration) => self.declared(declaration, server)?,
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(declaration) = &export.declaration {
                    self.declared(declaration, server)?;
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(expression) = export.declaration.as_expression() {
                    self.value(expression)?;
                }
            }
            Statement::ExpressionStatement(plain) => {
                self.value(&plain.expression)?;
            }
            Statement::ReturnStatement(left) => {
                let value = match &left.argument {
                    Some(argument) => self.value(argument)?,
                    None => Val::of(State::Undefined),
                };
                return Ok(Flow::Returned(value));
            }
            Statement::ThrowStatement(_) => return Err(Thrown(Vec::new())),
            Statement::BlockStatement(block) => return self.statements(&block.body, server),
            Statement::IfStatement(branch) => {
                let test = self.value(&branch.test)?;
                let taken = match test.truth() {
                    Some(true) => Some(&branch.consequent),
                    Some(false) => branch.alternate.as_ref(),
                    None if self.leaves(branch.span) => return Ok(Flow::Unsure),
                    None => None,
                };
                if let Some(taken) = taken {
                    return self.statement(taken, server).map_err(|Thrown(mut causes)| {
                        causes.extend(test.causes.iter().cloned());
                        Thrown(causes)
                    });
                }
            }
            Statement::TryStatement(attempt) => {
                let mut flow = self.statements(&attempt.block.body, server);
                if let (Err(_), Some(handler)) = (&flow, &attempt.handler) {
                    flow = self.statements(&handler.body.body, server);
                }
                if let Some(last) = &attempt.finalizer {
                    self.statements(&last.body, server)?;
                }
                return flow;
            }
            Statement::SwitchStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::ForInStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
                if self.leaves(statement.span()) =>
            {
                return Ok(Flow::Unsure);
            }
            _ => {}
        }
        Ok(Flow::Next)
    }

    fn statements(&mut self, statements: &'b [Statement<'b>], server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        for statement in statements {
            match self.statement(statement, server)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    /// The variables without which loading the module throws.
    pub fn load(mut self, server: &HashSet<SymbolId>) -> Vec<Cause> {
        let mut causes = Vec::new();
        for statement in &self.module.parsed.program.body {
            if let Err(Thrown(found)) = self.statement(statement, server) {
                causes.extend(found);
            }
        }
        causes
    }

    fn body(&mut self, params: &'b FormalParameters<'b>, given: &[Val]) -> Result<(), Thrown> {
        for (at, parameter) in params.items.iter().enumerate() {
            let Some(symbol) = parameter.pattern.get_binding_identifier().and_then(|id| id.symbol_id.get()) else {
                continue;
            };
            let value = match (given.get(at), &parameter.initializer) {
                (Some(value), _) => value.clone(),
                (None, Some(initial)) => self.value(initial)?,
                (None, None) => Val::of(State::Undefined),
            };
            self.locals.insert(symbol, value);
        }
        Ok(())
    }

    fn run(&mut self, symbol: SymbolId, given: &[Val]) -> Evaluated {
        let none = HashSet::new();
        let (params, statements) = match self.module.declaration(symbol) {
            AstKind::Function(function) if !function.generator => match &function.body {
                Some(body) => (&function.params, &body.statements),
                None => return Ok(Val::unknown()),
            },
            AstKind::VariableDeclarator(declarator) => {
                match declarator.init.as_ref().map(|init| init.get_inner_expression()) {
                    Some(oxc_ast::ast::Expression::ArrowFunctionExpression(arrow)) => {
                        self.body(&arrow.params, given)?;
                        if let Some(expression) = arrow.body.as_expression() {
                            return self.value(expression);
                        }
                        let Some(body) = arrow.body.as_function_body() else {
                            return Ok(Val::unknown());
                        };
                        (&arrow.params, &body.statements)
                    }
                    Some(oxc_ast::ast::Expression::FunctionExpression(function)) => match &function.body {
                        Some(body) => (&function.params, &body.statements),
                        None => return Ok(Val::unknown()),
                    },
                    _ => return Ok(Val::unknown()),
                }
            }
            _ => return Ok(Val::unknown()),
        };
        self.body(params, given)?;
        Ok(match self.statements(statements, &none)? {
            Flow::Returned(value) => value,
            Flow::Next | Flow::Unsure => Val::unknown(),
        })
    }

    /// Calls a function of this module or of one it imports.
    pub fn followed(&mut self, symbol: SymbolId, given: &[Val]) -> Evaluated {
        if self.module.is_import(symbol) {
            let found = self.elsewhere(symbol, |there, found| there.run(found, given));
            return found.unwrap_or_else(|| Ok(Val::unknown()));
        }
        if self.depth >= MAX_DEPTH {
            return Ok(Val::unknown());
        }
        let outer = self.locals.clone();
        self.depth += 1;
        let found = self.run(symbol, given);
        self.depth -= 1;
        self.locals = outer;
        found
    }
}
