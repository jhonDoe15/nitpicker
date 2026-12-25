use super::Site;
use crate::context::calls::{Catch, Constant};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement, TryStatement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

fn leaves(statements: &[Statement]) -> bool {
    statements
        .iter()
        .any(|statement| matches!(statement, Statement::ReturnStatement(_) | Statement::ThrowStatement(_)))
}

impl<'a> Site<'_, 'a> {
    pub fn handler(&self, statements: &[Statement<'a>], only: bool) -> Catch {
        let mut caught = Catch {
            only,
            ..Catch::default()
        };
        for statement in statements {
            match statement {
                Statement::ReturnStatement(it) if caught.substitute.is_none() => {
                    let value = it.argument.as_ref();
                    caught.substitute = value.and_then(|value| self.substitute(value));
                    caught.other |= value.is_some() && caught.substitute.is_none();
                }
                Statement::ThrowStatement(_) => caught.rethrows = true,
                _ => caught.other = true,
            }
        }
        caught
    }

    fn handled(&self, statement: &TryStatement<'a>, call: Span) -> Option<Catch> {
        let handler = statement.handler.as_ref()?;
        let body = &statement.block.body;
        let simple = matches!(
            body.first(),
            Some(Statement::ExpressionStatement(_) | Statement::ReturnStatement(_) | Statement::VariableDeclaration(_))
        );
        let only = body.len() == 1 && simple && body[0].span().contains_inclusive(call);
        let mut caught = self.handler(&handler.body.body, only);
        if statement
            .finalizer
            .as_ref()
            .is_some_and(|finalizer| leaves(&finalizer.body))
        {
            (caught.substitute, caught.other) = (None, true);
        }
        Some(caught)
    }

    pub fn substitute(&self, value: &Expression<'a>) -> Option<Constant> {
        match value.get_inner_expression() {
            Expression::ArrayExpression(list) if list.elements.is_empty() => Some("[]".to_string().into()),
            Expression::ObjectExpression(object) if object.properties.is_empty() => Some("{}".to_string().into()),
            other => self.constant(other),
        }
    }

    pub fn catch(&self, node: NodeId) -> Option<Catch> {
        let span = self.kind(node).span();
        let mut child = node;
        for ancestor in self.semantic.nodes().ancestor_ids(node) {
            match self.kind(ancestor) {
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return None,
                AstKind::TryStatement(statement) if self.kind(child).span() == statement.block.span => {
                    if let Some(found) = self.handled(statement, span) {
                        return Some(found);
                    }
                }
                _ => {}
            }
            child = ancestor;
        }
        None
    }
}
