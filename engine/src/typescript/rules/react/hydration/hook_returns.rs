//! `reach/browser-hooks.mts` `returnsTypeofTest`: whether every value a hook returns is a combination of `typeof`
//! checks on browser globals.
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Class, Declaration, ExportDefaultDeclarationKind, Expression, Function,
    FunctionBody, Program, ReturnStatement, Statement, VariableDeclaration,
};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::ScopeFlags;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};
use std::collections::HashMap;

pub const BROWSER_GLOBALS: [&str; 6] = [
    "window",
    "document",
    "navigator",
    "localStorage",
    "sessionStorage",
    "matchMedia",
];

fn without_parentheses<'b, 'a>(mut expression: &'b Expression<'a>) -> &'b Expression<'a> {
    while let Expression::ParenthesizedExpression(inner) = expression {
        expression = &inner.expression;
    }
    expression
}

fn typeof_global(expression: &Expression) -> bool {
    let Expression::UnaryExpression(unary) = without_parentheses(expression) else {
        return false;
    };
    matches!(
        &unary.argument,
        Expression::Identifier(name)
            if unary.operator == UnaryOperator::Typeof && BROWSER_GLOBALS.contains(&name.name.as_str())
    )
}

fn is_typeof_comparison(expression: &Expression) -> bool {
    let Expression::BinaryExpression(binary) = expression else {
        return false;
    };
    let equality = matches!(
        binary.operator,
        BinaryOperator::Equality
            | BinaryOperator::StrictEquality
            | BinaryOperator::Inequality
            | BinaryOperator::StrictInequality
    );
    equality && (typeof_global(&binary.left) || typeof_global(&binary.right))
}

fn is_typeof_combination(expression: &Expression) -> bool {
    let mut pending = vec![expression];
    let mut at = 0;
    while at < pending.len() {
        let node = without_parentheses(pending[at]);
        at += 1;
        let operands: Vec<&Expression> = match node {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => vec![&unary.argument],
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::Coalesce => {
                vec![&logical.left, &logical.right]
            }
            _ => Vec::new(),
        };
        if operands.is_empty() && !is_typeof_comparison(node) {
            return false;
        }
        pending.extend(operands);
    }
    true
}

#[derive(Default)]
struct Returns {
    count: usize,
    typeof_only: bool,
}

impl<'a> Visit<'a> for Returns {
    fn visit_return_statement(&mut self, it: &ReturnStatement<'a>) {
        self.count += 1;
        self.typeof_only &= it.argument.as_ref().is_some_and(is_typeof_combination);
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}
}

fn block_returns_typeof(body: &FunctionBody) -> bool {
    let mut returns = Returns {
        count: 0,
        typeof_only: true,
    };
    walk::walk_function_body(&mut returns, body);
    returns.count > 0 && returns.typeof_only
}

fn function_returns_typeof(function: &Function) -> bool {
    function.body.as_ref().is_some_and(|body| block_returns_typeof(body))
}

fn arrow_returns_typeof(arrow: &ArrowFunctionExpression) -> bool {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => block_returns_typeof(body),
        other => other.as_expression().is_some_and(is_typeof_combination),
    }
}

fn declared_value(variables: &VariableDeclaration, found: &mut HashMap<String, bool>) {
    let mut seen: Vec<&str> = Vec::new();
    for declarator in &variables.declarations {
        let Some(id) = declarator.id.get_binding_identifier() else {
            continue;
        };
        if seen.contains(&id.name.as_str()) {
            continue;
        }
        seen.push(id.name.as_str());
        let verdict = match declarator.init.as_ref().map(without_parentheses) {
            Some(Expression::ArrowFunctionExpression(arrow)) => arrow_returns_typeof(arrow),
            Some(Expression::FunctionExpression(function)) => function_returns_typeof(function),
            _ => continue,
        };
        found.entry(id.name.to_string()).or_insert(verdict);
    }
}

fn declared_function(function: &Function, found: &mut HashMap<String, bool>) {
    if let Some(id) = &function.id {
        found
            .entry(id.name.to_string())
            .or_insert_with(|| function_returns_typeof(function));
    }
}

/// `declaredFunction` and `returnsTypeofTest` for every top-level name: whether the first function declared under
/// it returns only `typeof` combinations.
pub fn declared_verdicts(program: &Program) -> HashMap<String, bool> {
    let mut found = HashMap::new();
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => declared_function(function, &mut found),
            Statement::VariableDeclaration(variables) => declared_value(variables, &mut found),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => declared_function(function, &mut found),
                Declaration::VariableDeclaration(variables) => declared_value(variables, &mut found),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(function) = &export.declaration {
                    declared_function(function, &mut found);
                }
            }
            _ => {}
        }
    }
    found
}
