//! Which fields a `toJSON` of a model leaves out.
use super::Shape;
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{bare, is_empty, property, string};
use crate::typescript::row_changes::values::{At, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, ObjectPropertyKind, UnaryOperator};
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
                    shape.all_unsent |= !self.removed(function, Some(returned), &mut shape.unsent);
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

    /// The names that a function deletes or empties, on the object named `of` or in a `toJSON`. False when the
    /// function does something else with the object, so that what it leaves out cannot be told.
    pub fn removed(&mut self, function: At, of: Option<&str>, into: &mut BTreeSet<String>) -> bool {
        let file = &self.project.files[function.0];
        let region = file.kind(function.1).span();
        let copies: Vec<&str> = file
            .nodes
            .within(region)
            .filter_map(|(_, kind)| match kind {
                AstKind::VariableDeclarator(found) if found.init.as_ref().is_some_and(is_copy) => {
                    found.id.get_binding_identifier().map(|id| id.name.as_str())
                }
                _ => None,
            })
            .collect();
        let target = |name: &str| of.map_or_else(|| copies.contains(&name), |of| of == name);
        let answers = |value: &Expression| match bare(value) {
            Expression::Identifier(name) => target(&name.name),
            Expression::ThisExpression(_) => of.is_none(),
            value => of.is_none() && is_copy(value),
        };
        let fits = |object: &Expression| match bare(object) {
            Expression::Identifier(name) => of.is_none_or(|_| target(&name.name)),
            _ => of.is_none(),
        };
        if let AstKind::ArrowFunctionExpression(arrow) = file.kind(function.1)
            && arrow.get_expression().is_some_and(|body| !answers(body))
        {
            return false;
        }
        for (id, kind) in file.nodes.within(region) {
            match kind {
                AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                    into.extend(named(bare(&unary.argument), &fits));
                }
                AstKind::AssignmentExpression(assignment) if is_empty(&assignment.right) => {
                    if let AssignmentTarget::StaticMemberExpression(member) = &assignment.left
                        && fits(&member.object)
                    {
                        into.insert(member.property.name.to_string());
                    }
                }
                AstKind::ReturnStatement(found) => {
                    let value = found.argument.as_ref();
                    if file.nodes.function(id) == Some(function.1) && value.is_some_and(|value| !answers(value)) {
                        return false;
                    }
                }
                AstKind::IdentifierReference(name) if target(&name.name) => match file.nodes.above(id).1 {
                    AstKind::StaticMemberExpression(_) | AstKind::ReturnStatement(_) => {}
                    AstKind::ComputedMemberExpression(member) if string(&member.expression).is_some() => {}
                    AstKind::ArrowFunctionExpression(_) | AstKind::ExpressionStatement(_) => {}
                    _ => return false,
                },
                _ => {}
            }
        }
        true
    }
}

fn named(target: &Expression, fits: &impl Fn(&Expression) -> bool) -> Option<String> {
    match target {
        Expression::StaticMemberExpression(member) if fits(&member.object) => Some(member.property.name.to_string()),
        Expression::ComputedMemberExpression(member) if fits(&member.object) => {
            string(&member.expression).map(str::to_string)
        }
        _ => None,
    }
}

/// `this.toObject()`, `this.toJSON()`, `this.get()` or a spread of the data of `this`.
fn is_copy(value: &Expression) -> bool {
    match bare(value) {
        Expression::CallExpression(call) => matches!(&call.callee, Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "toObject" | "toJSON" | "get")
                && matches!(member.object, Expression::ThisExpression(_) | Expression::Super(_))),
        Expression::ObjectExpression(found) => found.properties.iter().any(
            |property| matches!(property, ObjectPropertyKind::SpreadProperty(spread) if is_copy(&spread.argument)),
        ),
        Expression::StaticMemberExpression(member) => {
            member.property.name == "dataValues" && matches!(member.object, Expression::ThisExpression(_))
        }
        _ => false,
    }
}
