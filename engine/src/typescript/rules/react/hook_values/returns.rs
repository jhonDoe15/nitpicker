//! A function that a call by name can reach: its returns, its own `const` declarations and the names it binds.
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingIdentifier, Expression, FormalParameters, Function, FunctionBody, Statement,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub enum Code<'b, 'a> {
    Block(&'b FunctionBody<'a>),
    Expression(&'b Expression<'a>),
}

#[derive(Clone, Copy)]
pub struct Callable<'b, 'a> {
    params: &'b FormalParameters<'a>,
    code: Code<'b, 'a>,
}

pub fn function<'b, 'a>(function: &'b Function<'a>) -> Option<Callable<'b, 'a>> {
    let plain = !function.r#async && !function.generator;
    let body = function.body.as_deref().filter(|_| plain)?;
    Some(Callable {
        params: &function.params,
        code: Code::Block(body),
    })
}

pub fn arrow<'b, 'a>(arrow: &'b ArrowFunctionExpression<'a>) -> Option<Callable<'b, 'a>> {
    if arrow.r#async {
        return None;
    }
    let code = match arrow.get_expression() {
        Some(expression) => Code::Expression(expression),
        None => Code::Block(arrow.get_function_body()?),
    };
    Some(Callable {
        params: &arrow.params,
        code,
    })
}

pub struct Collected<'b, 'a> {
    pub returns: Vec<Option<&'b Expression<'a>>>,
    pub constants: Vec<&'b VariableDeclarator<'a>>,
    names: Names,
}

impl Collected<'_, '_> {
    /// How many bindings anywhere in the function have this name.
    pub fn bindings(&self, name: &str) -> usize {
        self.names.0.get(name).copied().unwrap_or_default()
    }
}

#[derive(Default)]
struct Names(HashMap<String, usize>);

impl<'a> Visit<'a> for Names {
    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        *self.0.entry(identifier.name.to_string()).or_default() += 1;
    }
}

fn visit<'b, 'a>(statement: &'b Statement<'a>, returns: &mut Vec<Option<&'b Expression<'a>>>) {
    let mut each = |statements: &'b [Statement<'a>]| statements.iter().for_each(|one| visit(one, returns));
    match statement {
        Statement::ReturnStatement(found) => returns.push(found.argument.as_ref()),
        Statement::BlockStatement(block) => each(&block.body),
        Statement::SwitchStatement(switch) => switch.cases.iter().for_each(|case| each(&case.consequent)),
        Statement::TryStatement(tried) => {
            each(&tried.block.body);
            if let Some(handler) = &tried.handler {
                each(&handler.body.body);
            }
            if let Some(finalizer) = &tried.finalizer {
                each(&finalizer.body);
            }
        }
        Statement::IfStatement(branch) => {
            visit(&branch.consequent, returns);
            if let Some(other) = &branch.alternate {
                visit(other, returns);
            }
        }
        Statement::ForStatement(looped) => visit(&looped.body, returns),
        Statement::ForInStatement(looped) => visit(&looped.body, returns),
        Statement::ForOfStatement(looped) => visit(&looped.body, returns),
        Statement::WhileStatement(looped) => visit(&looped.body, returns),
        Statement::DoWhileStatement(looped) => visit(&looped.body, returns),
        Statement::LabeledStatement(labeled) => visit(&labeled.body, returns),
        _ => {}
    }
}

/// `None` when the body can reach its end without a `return`, and so can answer `undefined`.
pub fn of<'b, 'a>(callable: Callable<'b, 'a>) -> Option<Collected<'b, 'a>> {
    let mut names = Names::default();
    names.visit_formal_parameters(callable.params);
    let mut returns = Vec::new();
    let mut constants = Vec::new();
    match callable.code {
        Code::Expression(expression) => returns.push(Some(expression)),
        Code::Block(body) => {
            let last = body.statements.last();
            if !matches!(last, Some(Statement::ReturnStatement(_) | Statement::ThrowStatement(_))) {
                return None;
            }
            names.visit_function_body(body);
            for statement in &body.statements {
                if let Statement::VariableDeclaration(each) = statement {
                    if each.kind == VariableDeclarationKind::Const {
                        constants.extend(each.declarations.iter());
                    }
                }
                visit(statement, &mut returns);
            }
        }
    }
    Some(Collected {
        returns,
        constants,
        names,
    })
}
