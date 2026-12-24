use super::handlers::Accepted;
use crate::typescript::resolve::with_side_parsed;
use oxc_ast::ast::{BindingPattern, ExportDefaultDeclarationKind, Expression, FormalParameters, Program};
use oxc_ast::ast::{Statement, UnaryOperator};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};
use std::path::Path;

struct Method {
    request: String,
    names: Vec<String>,
}

impl Method {
    fn is(&self, value: &Expression) -> bool {
        match value.get_inner_expression() {
            Expression::Identifier(name) => self.names.iter().any(|known| known == name.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "method"
                    && matches!(&member.object, Expression::Identifier(object) if object.name == self.request.as_str())
            }
            _ => false,
        }
    }

    fn compared<'a>(&self, test: &'a Expression<'a>, operator: BinaryOperator) -> Option<&'a str> {
        let Expression::BinaryExpression(binary) = test.get_inner_expression() else { return None };
        if binary.operator != operator {
            return None;
        }
        let (method, name) = match self.is(&binary.left) {
            true => (&binary.left, &binary.right),
            false => (&binary.right, &binary.left),
        };
        let Expression::StringLiteral(name) = name.get_inner_expression() else { return None };
        self.is(method).then(|| name.value.as_str()).flatten()
    }

    fn let_past(&self, test: &Expression) -> Option<Vec<String>> {
        if let Some(name) = self.compared(test, BinaryOperator::StrictInequality) {
            return Some(vec![name.to_string()]);
        }
        if let Some(name) = self.compared(test, BinaryOperator::Inequality) {
            return Some(vec![name.to_string()]);
        }
        match test.get_inner_expression() {
            Expression::LogicalExpression(both) if both.operator == LogicalOperator::And => {
                let mut names = self.let_past(&both.left)?;
                names.extend(self.let_past(&both.right)?);
                Some(names)
            }
            Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => {
                let Expression::CallExpression(call) = not.argument.get_inner_expression() else { return None };
                let Expression::StaticMemberExpression(member) = &call.callee else { return None };
                let Expression::ArrayExpression(list) = member.object.get_inner_expression() else { return None };
                let asks = member.property.name == "includes"
                    && call.arguments.first().and_then(|first| first.as_expression()).is_some_and(|it| self.is(it));
                let names = list.elements.iter().map(|element| match element.as_expression()? {
                    Expression::StringLiteral(name) => name.value.as_str().map(String::from),
                    _ => None,
                });
                asks.then(|| names.collect()).flatten()
            }
            _ => None,
        }
    }
}

fn sends_error(value: &Expression) -> bool {
    let is_error = |value: Option<&Expression>| {
        matches!(value, Some(Expression::NumericLiteral(code)) if code.value >= 400.0)
    };
    match value.get_inner_expression() {
        Expression::CallExpression(call) => {
            let first = call.arguments.first().and_then(|first| first.as_expression());
            match &call.callee {
                Expression::StaticMemberExpression(member) => {
                    let status = matches!(member.property.name.as_str(), "status" | "writeHead" | "sendStatus");
                    status && is_error(first) || sends_error(&member.object)
                }
                _ => false,
            }
        }
        Expression::AwaitExpression(wait) => sends_error(&wait.argument),
        Expression::AssignmentExpression(assignment) => is_error(Some(&assignment.right)),
        _ => false,
    }
}

fn fails(statements: &[&Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::ThrowStatement(_) => true,
        Statement::ExpressionStatement(expression) => sends_error(&expression.expression),
        Statement::ReturnStatement(done) => done.argument.as_ref().is_some_and(sends_error),
        _ => false,
    })
}

fn body<'s, 'a>(statement: &'s Statement<'a>) -> Vec<&'s Statement<'a>> {
    match statement {
        Statement::BlockStatement(block) => block.body.iter().collect(),
        statement => vec![statement],
    }
}

fn returns(statements: &[&Statement]) -> bool {
    matches!(statements.last(), Some(Statement::ReturnStatement(_) | Statement::ThrowStatement(_)))
}

fn is_preparation(statement: &Statement) -> bool {
    match statement {
        Statement::VariableDeclaration(_) => true,
        Statement::ExpressionStatement(expression) => matches!(&expression.expression,
            Expression::CallExpression(call) if matches!(&call.callee,
                Expression::StaticMemberExpression(member) if member.property.name == "setHeader")),
        _ => false,
    }
}

fn guarded(statements: &[Statement], method: &Method) -> Option<Vec<String>> {
    let first = statements.iter().find(|statement| !is_preparation(statement))?;
    let Statement::IfStatement(check) = first else { return None };
    let refusal = body(&check.consequent);
    let is_guard = check.alternate.is_none() && returns(&refusal) && fails(&refusal);
    method.let_past(&check.test).filter(|_| is_guard)
}

fn at_the_end(statements: &[Statement], method: &Method) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut rest = statements.iter().filter(|statement| !is_preparation(statement)).peekable();
    while let Some(statement) = rest.next() {
        let is_last = rest.peek().is_none();
        match statement {
            Statement::SwitchStatement(choice) if is_last && method.is(&choice.discriminant) => {
                let default = choice.cases.iter().find(|case| case.test.is_none())?;
                for case in choice.cases.iter().filter_map(|case| case.test.as_ref()) {
                    let Expression::StringLiteral(name) = case else { return None };
                    names.push(name.value.as_str()?.to_string());
                }
                let refusal: Vec<&Statement> = default.consequent.iter().flat_map(body).collect();
                return fails(&refusal).then_some(names);
            }
            Statement::IfStatement(check) => {
                let mut check = check;
                loop {
                    let branch = body(&check.consequent);
                    let name = method.compared(&check.test, BinaryOperator::StrictEquality)?;
                    if !fails(&branch) {
                        names.push(name.to_string());
                    }
                    match &check.alternate {
                        Some(Statement::IfStatement(next)) => check = next,
                        Some(last) => return (is_last && fails(&body(last))).then_some(names),
                        None if returns(&branch) && !is_last => break,
                        None => return None,
                    }
                }
            }
            other => return (is_last && !names.is_empty() && fails(&[other])).then_some(names),
        }
    }
    None
}

fn method_of<'a>(params: &FormalParameters<'a>, statements: &[Statement<'a>]) -> Method {
    let mut method = Method { request: String::new(), names: Vec::new() };
    let from_pattern = |pattern: &BindingPattern, names: &mut Vec<String>| {
        let BindingPattern::ObjectPattern(object) = pattern else { return };
        for property in object.properties.iter().filter(|property| property.key.is_specific_static_name("method")) {
            names.extend(property.value.get_binding_identifiers().iter().map(|name| name.name.to_string()));
        }
    };
    match params.items.first().map(|first| &first.pattern) {
        Some(BindingPattern::BindingIdentifier(name)) => method.request = name.name.to_string(),
        Some(pattern) => from_pattern(pattern, &mut method.names),
        None => {}
    }
    for statement in statements {
        let Statement::VariableDeclaration(variables) = statement else { continue };
        for declarator in &variables.declarations {
            match declarator.init.as_ref().map(|init| init.get_inner_expression()) {
                Some(Expression::Identifier(from)) if from.name == method.request.as_str() => {
                    from_pattern(&declarator.id, &mut method.names);
                }
                Some(value) if method.is(value) => {
                    method.names.extend(declarator.id.get_binding_identifiers().iter().map(|it| it.name.to_string()));
                }
                _ => {}
            }
        }
    }
    method
}

fn handler<'s, 'a>(program: &'s Program<'a>) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    let exported = program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => Some(&export.declaration),
        _ => None,
    })?;
    match exported {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
            Some((&function.params, function.body.as_ref()?.statements.as_slice()))
        }
        other => match wrapped(other.as_expression()?) {
            Expression::Identifier(name) => named(program, name.name.as_str()),
            value => of_value(value),
        },
    }
}

fn wrapped<'s, 'a>(value: &'s Expression<'a>) -> &'s Expression<'a> {
    let value = value.get_inner_expression();
    let Expression::CallExpression(call) = value else { return value };
    match call.arguments.as_slice() {
        [only] => only.as_expression().map_or(value, wrapped),
        _ => value,
    }
}

fn of_value<'s, 'a>(value: &'s Expression<'a>) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    match value {
        Expression::FunctionExpression(function) => {
            Some((&function.params, function.body.as_ref()?.statements.as_slice()))
        }
        Expression::ArrowFunctionExpression(arrow) => {
            Some((&arrow.params, arrow.body.as_function_body()?.statements.as_slice()))
        }
        _ => None,
    }
}

fn named<'s, 'a>(program: &'s Program<'a>, wanted: &str) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    program.body.iter().find_map(|statement| match statement {
        Statement::FunctionDeclaration(function) if function.id.as_ref().is_some_and(|id| id.name == wanted) => {
            Some((&*function.params, function.body.as_ref()?.statements.as_slice()))
        }
        Statement::VariableDeclaration(variables) => variables.declarations.iter().find_map(|declarator| {
            let is_it = declarator.id.get_binding_identifiers().iter().any(|id| id.name == wanted);
            is_it.then(|| of_value(declarator.init.as_ref()?.get_inner_expression())).flatten()
        }),
        _ => None,
    })
}

pub fn of_page_handler(path: &Path) -> Accepted {
    let Some(text) = crate::engine::source::read_text(path) else { return Accepted::Any };
    let found = with_side_parsed(&path.to_string_lossy(), &text, |parsed| {
        let (params, statements) = handler(parsed.program)?;
        let method = method_of(params, statements);
        guarded(statements, &method).or_else(|| at_the_end(statements, &method))
    });
    found.flatten().map_or(Accepted::Any, Accepted::Only)
}
