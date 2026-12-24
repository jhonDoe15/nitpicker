use super::expressions::{key_name, node};
use super::{Pattern, Stmt};
use oxc_ast::ast::{BindingPattern, ForStatementInit, ForStatementLeft, Statement, VariableDeclaration};

pub fn pattern(binding: &BindingPattern) -> Pattern {
    match binding {
        BindingPattern::BindingIdentifier(identifier) => Pattern::Name(identifier.name.to_string()),
        BindingPattern::ObjectPattern(object) => {
            let fields = object
                .properties
                .iter()
                .filter_map(|property| Some((key_name(&property.key)?, pattern(&property.value))));
            let rest = object.rest.as_ref().and_then(|rest| match pattern(&rest.argument) {
                Pattern::Name(name) => Some(name),
                _ => None,
            });
            Pattern::Object(fields.collect(), rest)
        }
        BindingPattern::ArrayPattern(array) => Pattern::Array(
            array
                .elements
                .iter()
                .map(|element| element.as_ref().map(pattern))
                .collect(),
        ),
        BindingPattern::AssignmentPattern(assignment) => pattern(&assignment.left),
    }
}

pub fn variables(declaration: &VariableDeclaration, found: &mut Vec<Stmt>) {
    for declarator in &declaration.declarations {
        let value = declarator.init.as_ref().map(node);
        found.push(Stmt::Let(pattern(&declarator.id), value));
    }
}

pub fn statements(list: &[Statement]) -> Vec<Stmt> {
    let mut found = Vec::new();
    list.iter().for_each(|each| statement(each, &mut found));
    found
}

fn one(each: &Statement) -> Vec<Stmt> {
    let mut found = Vec::new();
    statement(each, &mut found);
    found
}

fn left(left: &ForStatementLeft) -> Option<Pattern> {
    match left {
        ForStatementLeft::VariableDeclaration(declaration) => declaration
            .declarations
            .first()
            .map(|declarator| pattern(&declarator.id)),
        _ => None,
    }
}

pub fn statement(each: &Statement, found: &mut Vec<Stmt>) {
    match each {
        Statement::VariableDeclaration(declaration) => variables(declaration, found),
        Statement::ExpressionStatement(expression) => found.push(Stmt::Expr(node(&expression.expression))),
        Statement::ReturnStatement(statement) => found.push(Stmt::Return(statement.argument.as_ref().map(node))),
        Statement::ThrowStatement(statement) => found.push(Stmt::Expr(node(&statement.argument))),
        Statement::IfStatement(branch) => {
            let other = branch.alternate.as_ref().map(one).unwrap_or_default();
            found.push(Stmt::If(node(&branch.test), one(&branch.consequent), other));
        }
        Statement::BlockStatement(block) => found.push(Stmt::Block(statements(&block.body))),
        Statement::ForOfStatement(each) => {
            found.push(Stmt::Loop(left(&each.left), Some(node(&each.right)), one(&each.body)))
        }
        Statement::ForInStatement(each) => found.push(Stmt::Loop(None, None, one(&each.body))),
        Statement::ForStatement(each) => {
            if let Some(ForStatementInit::VariableDeclaration(declaration)) = &each.init {
                variables(declaration, found);
            }
            found.push(Stmt::Loop(None, None, one(&each.body)));
        }
        Statement::WhileStatement(each) => {
            found.push(Stmt::Loop(None, None, one(&each.body)));
        }
        Statement::DoWhileStatement(each) => found.push(Stmt::Loop(None, None, one(&each.body))),
        Statement::TryStatement(attempt) => {
            found.push(Stmt::Block(statements(&attempt.block.body)));
            if let Some(handler) = &attempt.handler {
                found.push(Stmt::Block(statements(&handler.body.body)));
            }
            if let Some(finally) = &attempt.finalizer {
                found.push(Stmt::Block(statements(&finally.body)));
            }
        }
        Statement::SwitchStatement(switch) => {
            found.push(Stmt::Expr(node(&switch.discriminant)));
            for case in &switch.cases {
                found.push(Stmt::Block(statements(&case.consequent)));
            }
        }
        Statement::LabeledStatement(labeled) => statement(&labeled.body, found),
        Statement::FunctionDeclaration(function) => {
            if let Some(id) = &function.id {
                let function = super::declarations::function(function, id.name.as_str());
                found.push(Stmt::Function(id.name.to_string(), function));
            }
        }
        Statement::ClassDeclaration(class) => found.push(Stmt::Class(super::declarations::class(class))),
        _ => {}
    }
}
