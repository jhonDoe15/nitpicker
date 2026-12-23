//! The returns and `const` declarations of one function body, those of the functions inside it left out.
use oxc_ast::ast::{Expression, Statement, VariableDeclarationKind, VariableDeclarator};

#[derive(Default)]
pub struct Collected<'b, 'a> {
    pub returns: Vec<Option<&'b Expression<'a>>>,
    pub constants: Vec<&'b VariableDeclarator<'a>>,
}

fn collect<'b, 'a>(statements: &'b [Statement<'a>], found: &mut Collected<'b, 'a>) {
    for statement in statements {
        visit(statement, found);
    }
}

fn visit<'b, 'a>(statement: &'b Statement<'a>, found: &mut Collected<'b, 'a>) {
    match statement {
        Statement::ReturnStatement(each) => found.returns.push(each.argument.as_ref()),
        Statement::VariableDeclaration(each) if each.kind == VariableDeclarationKind::Const => {
            found.constants.extend(each.declarations.iter());
        }
        Statement::BlockStatement(each) => collect(&each.body, found),
        Statement::IfStatement(each) => {
            visit(&each.consequent, found);
            if let Some(other) = &each.alternate {
                visit(other, found);
            }
        }
        Statement::SwitchStatement(each) => each.cases.iter().for_each(|case| collect(&case.consequent, found)),
        Statement::TryStatement(each) => {
            collect(&each.block.body, found);
            if let Some(handler) = &each.handler {
                collect(&handler.body.body, found);
            }
            if let Some(finalizer) = &each.finalizer {
                collect(&finalizer.body, found);
            }
        }
        Statement::ForStatement(each) => visit(&each.body, found),
        Statement::ForInStatement(each) => visit(&each.body, found),
        Statement::ForOfStatement(each) => visit(&each.body, found),
        Statement::WhileStatement(each) => visit(&each.body, found),
        Statement::DoWhileStatement(each) => visit(&each.body, found),
        Statement::LabeledStatement(each) => visit(&each.body, found),
        _ => {}
    }
}

/// `None` when the body can reach its end without a `return`, and so can answer `undefined`.
pub fn of<'b, 'a>(statements: &'b [Statement<'a>]) -> Option<Collected<'b, 'a>> {
    if !matches!(statements.last(), Some(Statement::ReturnStatement(_) | Statement::ThrowStatement(_))) {
        return None;
    }
    let mut found = Collected::default();
    collect(statements, &mut found);
    Some(found)
}
