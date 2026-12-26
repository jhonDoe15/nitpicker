//! Whether what is spread still holds the value that was read from it.
use super::made::Sought;
use crate::typescript::overwritten::inputs::{Part, Path};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, UnaryOperator};
use oxc_span::{GetSpan, Span};

impl<'b> Sought<'_, 'b> {
    /// Nothing between reading the value and the spread writes or deletes it, or what holds it.
    pub fn still_held(&self, spread: u32) -> bool {
        let between = |span: Span| span.start > self.from.get() && span.start < spread;
        let nodes = self.inputs.nodes;
        if let Some(Part::Variable(symbol)) = self.path.first() {
            let mut references = nodes.semantic.scoping().get_resolved_references(*symbol);
            let reassigned = references.any(|reference| {
                reference.is_write() && between(nodes.semantic.nodes().kind(reference.node_id()).span())
            });
            if reassigned {
                return false;
            }
        }
        let held = |written: Option<Path>| written.is_some_and(|written| self.path.starts_with(&written));
        !nodes.semantic.nodes().iter().any(|node| match node.kind() {
            AstKind::AssignmentExpression(assignment) if between(assignment.span) => {
                let target = assignment.left.as_member_expression();
                target.is_some_and(|member| {
                    let mut path = self.inputs.path(member.object());
                    let name = member.static_property_name();
                    if let (Some(path), Some(name)) = (path.as_mut(), name.and_then(oxc_str::JSStr::as_str)) {
                        path.push(Part::Name(name.to_string()));
                        return self.path.starts_with(path);
                    }
                    false
                })
            }
            AstKind::UnaryExpression(unary) if between(unary.span) && unary.operator == UnaryOperator::Delete => {
                held(match &unary.argument {
                    Expression::ChainExpression(_) => None,
                    argument => self.inputs.path(argument),
                })
            }
            AstKind::CallExpression(call) if between(call.span) => self.writes_holder(call),
            _ => false,
        })
    }

    /// `Object.assign(o, ..)` and the writing calls of `Reflect` on the value or on what holds it.
    fn writes_holder(&self, call: &CallExpression<'b>) -> bool {
        let writes = matches!(
            self.inputs.nodes.text(call.callee.span()),
            "Object.assign" | "Reflect.set" | "Reflect.deleteProperty"
        );
        let target = call.arguments.first().and_then(Argument::as_expression);
        writes
            && target
                .and_then(|target| self.inputs.path(target))
                .is_some_and(|path| self.path.starts_with(&path))
    }
}
