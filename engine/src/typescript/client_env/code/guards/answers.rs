//! Another statement of the same function has the value meant for the browser.
use super::super::module::Module;
use super::fallbacks::{offers, within};
use super::leaves;
use oxc_ast::AstKind;
use oxc_ast::ast::Statement;
use oxc_span::{GetSpan, Span};

/// `if (process.env.NEXT_PUBLIC_URL) return ...`.
fn answers(module: &Module, statement: &Statement) -> bool {
    match statement {
        Statement::IfStatement(branch) => {
            let test = branch.test.span();
            leaves(&branch.consequent) && offers(module, test, Span::new(test.end, test.end))
        }
        _ => false,
    }
}

/// An earlier statement answers, or a later one does and the read only decides whether to leave before it.
fn in_block(module: &Module, statements: &[Statement], span: Span) -> bool {
    let Some(at) = statements.iter().position(|statement| within(statement.span(), span)) else {
        return false;
    };
    let is_passed = matches!(&statements[at], Statement::IfStatement(branch)
        if branch.alternate.is_none() && leaves(&branch.consequent));
    let returned = |statement: &Statement| match statement {
        Statement::ReturnStatement(left) => left.argument.as_ref().is_some_and(|value| {
            let value = value.span();
            offers(module, value, Span::new(value.end, value.end))
        }),
        _ => false,
    };
    statements[..at].iter().any(|statement| answers(module, statement))
        || is_passed
            && statements[at + 1..]
                .iter()
                .any(|each| answers(module, each) || returned(each))
}

pub fn has_answer(module: &Module, span: Span) -> bool {
    module.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::FunctionBody(body) if within(body.span, span) => in_block(module, &body.statements, span),
        AstKind::BlockStatement(block) if within(block.span, span) => in_block(module, &block.body, span),
        _ => false,
    })
}
