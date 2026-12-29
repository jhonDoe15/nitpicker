//! Which fields a `toJSON` of a model leaves out.
use super::Shape;
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{bare, is_empty, property};
use crate::typescript::row_changes::values::{At, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, UnaryOperator};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

impl<'a> Flow<'_, 'a> {
    /// Reads the options given for `toJSON`.
    pub fn transform(&mut self, file: usize, options: &'a Expression<'a>, shape: &mut Shape) {
        let Some((file, options)) = self.spelled(file, options) else {
            shape.all_unsent = true;
            return;
        };
        let Some(function) = property(options, "transform") else {
            return;
        };
        match self.function_of(file, function) {
            Some(function) => {
                if let Some(returned) = self.parameter_name(function, 1) {
                    self.removed(function, Some(returned), &mut shape.unsent);
                }
            }
            None => shape.all_unsent = true,
        }
    }

    pub fn function_of(&mut self, file: usize, value: &'a Expression<'a>) -> Option<At> {
        match bare(value) {
            Expression::FunctionExpression(function) => Some((file, function.node_id.get())),
            Expression::ArrowFunctionExpression(function) => Some((file, function.node_id.get())),
            other => match self.eval(file, other) {
                Value::Function(at) => Some(at),
                _ => None,
            },
        }
    }

    fn parameter_name(&self, function: At, index: usize) -> Option<&'a str> {
        let parameters = match self.project.files[function.0].kind(function.1) {
            AstKind::Function(found) => &found.params,
            AstKind::ArrowFunctionExpression(found) => &found.params,
            _ => return None,
        };
        let pattern = &parameters.items.get(index)?.pattern;
        pattern.get_binding_identifier().map(|id| id.name.as_str())
    }

    /// The names that a function deletes or empties, on anything or only on the object named `of`.
    pub fn removed(&mut self, function: At, of: Option<&str>, into: &mut BTreeSet<String>) {
        let file = &self.project.files[function.0];
        let region = file.kind(function.1).span();
        let fits = |object: &Expression| {
            of.is_none_or(|of| matches!(bare(object), Expression::Identifier(name) if name.name == of))
        };
        for (_, kind) in file.nodes.within(region) {
            match kind {
                AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                    if let Expression::StaticMemberExpression(member) = bare(&unary.argument)
                        && fits(&member.object)
                    {
                        into.insert(member.property.name.to_string());
                    }
                }
                AstKind::AssignmentExpression(assignment) if is_empty(&assignment.right) => {
                    if let AssignmentTarget::StaticMemberExpression(member) = &assignment.left
                        && fits(&member.object)
                    {
                        into.insert(member.property.name.to_string());
                    }
                }
                _ => {}
            }
        }
    }
}
