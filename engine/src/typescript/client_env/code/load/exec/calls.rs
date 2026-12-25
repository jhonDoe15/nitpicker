//! Functions that the code calls, run with what is known of their arguments.
use super::super::eval::{Eval, MAX_DEPTH};
use super::super::values::{Evaluated, State, Val};
use super::Flow;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, FormalParameters, Statement};
use oxc_semantic::SymbolId;
use std::collections::HashSet;

enum Body<'b> {
    Statements(&'b [Statement<'b>]),
    Value(&'b Expression<'b>),
}

struct Called<'b> {
    params: &'b FormalParameters<'b>,
    body: Body<'b>,
    is_async: bool,
}

fn declared<'b>(function: &'b oxc_ast::ast::Function<'b>) -> Option<Called<'b>> {
    let body = function.body.as_ref().filter(|_| !function.generator)?;
    Some(Called {
        params: &function.params,
        body: Body::Statements(&body.statements),
        is_async: function.r#async,
    })
}

fn of_expression<'b>(expression: &'b Expression<'b>) -> Option<Called<'b>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => {
            let body = match arrow.body.as_expression() {
                Some(value) => Body::Value(value),
                None => Body::Statements(&arrow.body.as_function_body()?.statements),
            };
            Some(Called {
                params: &arrow.params,
                body,
                is_async: arrow.r#async,
            })
        }
        Expression::FunctionExpression(function) => declared(function),
        _ => None,
    }
}

impl<'m, 'b> Eval<'m, 'b> {
    fn receive(&mut self, params: &'b FormalParameters<'b>, given: &[Val]) -> Evaluated {
        for (at, parameter) in params.items.iter().enumerate() {
            let missing = Val::of(State::Undefined);
            let handed = given.get(at).unwrap_or(&missing);
            let value = match &parameter.initializer {
                Some(initial) if handed.is_undefined() => self.value(initial)?,
                _ => handed.clone(),
            };
            if let Some(symbol) = parameter
                .pattern
                .get_binding_identifier()
                .and_then(|id| id.symbol_id.get())
            {
                self.bind(symbol, value);
            }
        }
        if let Some(rest) = &params.rest
            && let Some(symbol) = rest
                .rest
                .argument
                .get_binding_identifier()
                .and_then(|id| id.symbol_id.get())
        {
            let others = given.get(params.items.len()..).unwrap_or_default().to_vec();
            self.bind(symbol, Val::of(State::List(others)));
        }
        Ok(Val::unknown())
    }

    /// Runs a function, whose names end with it.
    fn run(&mut self, called: Called<'b>, given: &[Val]) -> Evaluated {
        if self.depth >= MAX_DEPTH {
            return Ok(Val::unknown());
        }
        let outer = self.locals.clone();
        let before = called.is_async.then(|| self.grown.clone());
        self.depth += 1;
        let found = self.receive(called.params, given).and_then(|_| match called.body {
            Body::Value(value) => self.value(value),
            Body::Statements(statements) => self.statements(statements, &HashSet::new()).map(|flow| match flow {
                Flow::Returned(value) => value,
                _ => Val::unknown(),
            }),
        });
        self.depth -= 1;
        self.locals = outer;
        if let Some(before) = before {
            self.grown = before;
        }
        match (called.is_async, found) {
            (false, found) => found,
            (true, Ok(_)) => Ok(Val::unknown()),
            (true, Err(thrown)) => Ok(Val::of(State::Rejected).because(&thrown.0)),
        }
    }

    pub fn inline(&mut self, function: &'b Expression<'b>, given: &[Val]) -> Evaluated {
        match of_expression(function) {
            Some(called) => self.run(called, given),
            None => Ok(Val::unknown()),
        }
    }

    /// Calls a function of this module or of one it imports.
    pub fn followed(&mut self, symbol: SymbolId, given: &[Val]) -> Evaluated {
        if self.module.is_import(symbol) {
            return self
                .elsewhere(symbol, Some(given))
                .unwrap_or_else(|| Ok(Val::unknown()));
        }
        let called = match self.module.declaration(symbol) {
            AstKind::Function(function) => declared(function),
            AstKind::VariableDeclarator(declarator) if !self.module.semantic.scoping().symbol_is_mutated(symbol) => {
                declarator.init.as_ref().and_then(of_expression)
            }
            _ => None,
        };
        called.map_or_else(|| Ok(Val::unknown()), |called| self.run(called, given))
    }
}
