//! What `this` stands for, from the function around it.
use super::Flow;
use super::params::SAVING;
use crate::typescript::row_changes::values::syntax::{argument, bare, string};
use crate::typescript::row_changes::values::{Doc, Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression};
use oxc_semantic::NodeId;

impl<'a> Flow<'_, 'a> {
    pub fn this(&mut self, file: usize, at: NodeId) -> Value {
        let project = self.project;
        let nodes = project.files[file].nodes.semantic.nodes();
        let Some(function) = std::iter::once(at)
            .chain(nodes.ancestor_ids(at))
            .find(|id| matches!(nodes.kind(*id), AstKind::Function(_)))
        else {
            return Value::Unknown;
        };
        let above = nodes.parent_node(function);
        match above.kind() {
            AstKind::MethodDefinition(method) => {
                let body = nodes.parent_node(above.id());
                let class = (file, nodes.parent_node(body.id()).id());
                if method.r#static || self.class(class).is_none() {
                    return Value::Unknown;
                }
                let constructor = method.kind == oxc_ast::ast::MethodDefinitionKind::Constructor;
                if let Some(model) = self.world.model_at.get(&class).copied() {
                    return if constructor {
                        Value::Unknown
                    } else {
                        Value::doc(Doc::of(model))
                    };
                }
                match self.sequelize_class(class, 0) {
                    Some(_) if constructor => Value::Unknown,
                    Some(core) => Value::doc(Doc::of(self.class_model(class, Library::Sequelize, core))),
                    None => Value::Instance(class),
                }
            }
            AstKind::AssignmentExpression(assignment) => {
                let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
                    return Value::Unknown;
                };
                let Expression::StaticMemberExpression(owner) = &member.object else {
                    return Value::Unknown;
                };
                let value = self.eval(file, &owner.object);
                match (owner.property.name.as_str(), value) {
                    ("methods", Value::Schema(at)) => self.schema_row(at),
                    ("prototype", Value::Model { model, .. }) => Value::doc(Doc::of(model)),
                    ("prototype", class @ Value::Class(_)) => self.member(class, "prototype"),
                    _ => Value::Unknown,
                }
            }
            AstKind::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = bare(&call.callee) else {
                    return Value::Unknown;
                };
                let method = member.property.name.as_str();
                let first = argument(&call.arguments, 0).and_then(string).unwrap_or_default();
                let saving = matches!(method, "pre" | "post") && SAVING.contains(&first);
                match self.eval(file, &member.object) {
                    Value::Schema(at) if method == "method" || saving => self.schema_row(at),
                    _ => Value::Unknown,
                }
            }
            _ => Value::Unknown,
        }
    }
}
