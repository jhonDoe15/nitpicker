//! What a parameter stands for, from how the function around it is used.
use super::Flow;
use crate::typescript::row_changes::values::syntax::{argument, bare, key, string};
use crate::typescript::row_changes::values::{At, Doc, Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;

const EACH: [&str; 8] = [
    "forEach",
    "map",
    "filter",
    "find",
    "some",
    "every",
    "flatMap",
    "findIndex",
];
pub(super) const SAVING: [&str; 3] = ["save", "validate", "init"];
const ROW_HOOKS: [&str; 8] = [
    "beforeSave",
    "afterSave",
    "beforeCreate",
    "afterCreate",
    "beforeUpdate",
    "afterUpdate",
    "beforeValidate",
    "afterValidate",
];

impl<'a> Flow<'_, 'a> {
    pub fn parameter(
        &mut self,
        file: usize,
        declaration: NodeId,
        pattern: &'a BindingPattern<'a>,
        span: Span,
    ) -> Value {
        let project = self.project;
        let nodes = project.files[file].nodes.semantic.nodes();
        let parameters = nodes.parent_node(declaration);
        let AstKind::FormalParameters(found) = parameters.kind() else {
            return Value::Unknown;
        };
        let here = nodes.kind(declaration).span();
        let Some(index) = found.items.iter().position(|item| item.span == here) else {
            return Value::Unknown;
        };
        let function = nodes.parent_node(parameters.id()).id();
        if let AstKind::FormalParameter(parameter) = nodes.kind(declaration)
            && (parameter.accessibility.is_some() || parameter.readonly || !parameter.decorators.is_empty())
            && matches!(nodes.parent_node(function).kind(), AstKind::MethodDefinition(_))
        {
            let value = self.injected(file, parameter);
            return self.part(value, pattern, span);
        }
        let value = self.argument_of((file, function), index);
        self.part(value, pattern, span)
    }

    fn argument_of(&mut self, function: At, index: usize) -> Value {
        let project = self.project;
        let file = &project.files[function.0];
        let (parent_id, parent) = file.nodes.above(function.1);
        let span = file.kind(function.1).span();
        match parent {
            AstKind::CallExpression(call) if call.callee.span() != span => {
                let position = call
                    .arguments
                    .iter()
                    .position(|one| one.span().contains_inclusive(span));
                self.callback(function.0, call, position.unwrap_or_default(), index)
            }
            AstKind::ObjectProperty(property) => {
                let name = key(&property.key).unwrap_or_default();
                if index == 0 && (name == "transform" || ROW_HOOKS.contains(&name)) {
                    self.owner_row(function.0, parent_id)
                } else {
                    self.callers_give(function, index)
                }
            }
            _ => self.callers_give(function, index),
        }
    }

    /// The row of the schema or model that the options around a node belong to.
    fn owner_row(&mut self, file: usize, node: NodeId) -> Value {
        let project = self.project;
        let nodes = &project.files[file].nodes;
        for above in nodes.semantic.nodes().ancestor_ids(node).collect::<Vec<_>>() {
            let value = match nodes.semantic.nodes().kind(above) {
                AstKind::NewExpression(made) => self.made(file, made),
                AstKind::CallExpression(call) => match bare(&call.callee) {
                    Expression::StaticMemberExpression(member) => match self.eval(file, &member.object) {
                        found @ Value::Schema(_) => found,
                        _ => self.call(file, call),
                    },
                    _ => self.call(file, call),
                },
                _ => continue,
            };
            match value {
                Value::Schema(at) => return self.schema_row(at),
                Value::Model { model, .. } => return Value::doc(Doc::of(model)),
                _ => {}
            }
        }
        Value::Unknown
    }

    pub fn schema_row(&mut self, at: At) -> Value {
        let shape = self.schema_shape(at);
        let model = self.world.models.iter().position(|model| model.shape == shape);
        model.map_or(Value::Unknown, |model| Value::doc(Doc::of(model)))
    }

    fn callback(&mut self, file: usize, call: &'a CallExpression<'a>, position: usize, index: usize) -> Value {
        let Expression::StaticMemberExpression(member) = bare(&call.callee) else {
            return Value::Unknown;
        };
        let method = member.property.name.as_str();
        let object = self.eval(file, &member.object);
        let first = argument(&call.arguments, 0).and_then(string).unwrap_or_default();
        match object {
            Value::List(element) => {
                let each = EACH.contains(&method) && index == 0;
                if each || matches!(method, "sort" | "toSorted") {
                    (*element).clone()
                } else if method == "then" && index == 0 {
                    Value::List(element)
                } else {
                    Value::Unknown
                }
            }
            Value::Query(query) => match (method, index) {
                ("then" | "transform", 0) | ("exec", 1) => query.result(),
                _ => Value::Unknown,
            },
            Value::Schema(at) if method == "post" && index == 0 && SAVING.contains(&first) => self.schema_row(at),
            Value::Model { model, .. } if method == "addHook" || ROW_HOOKS.contains(&method) => {
                let hook = if method == "addHook" { first } else { method };
                if index == 0 && ROW_HOOKS.contains(&hook) {
                    Value::doc(Doc::of(model))
                } else {
                    Value::Unknown
                }
            }
            Value::Class(class) if method == "addHook" || ROW_HOOKS.contains(&method) => {
                let hook = if method == "addHook" { first } else { method };
                match self.sequelize_class(class, 0) {
                    Some(core) if index == 0 && ROW_HOOKS.contains(&hook) => {
                        Value::doc(Doc::of(self.class_model(class, Library::Sequelize, core)))
                    }
                    _ => Value::Unknown,
                }
            }
            Value::Model { .. } | Value::Class(_) if index == 1 && position + 1 == call.arguments.len() => {
                self.call(file, call).awaited()
            }
            value if method == "then" && index == 0 => value.awaited(),
            _ => Value::Unknown,
        }
    }

    /// The calls of the project, by the name that is called, and the names used in other ways.
    fn index(&mut self) {
        if self.calls.is_some() {
            return;
        }
        let project = self.project;
        let mut found: HashMap<&'a str, Vec<At>> = HashMap::new();
        for (file, one) in project.files.iter().enumerate() {
            for (id, kind) in one.all() {
                match kind {
                    AstKind::CallExpression(call) => match bare(&call.callee) {
                        Expression::Identifier(name) => {
                            found.entry(name.name.as_str()).or_default().push((file, id));
                        }
                        Expression::StaticMemberExpression(member) => {
                            found.entry(member.property.name.as_str()).or_default().push((file, id));
                        }
                        _ => {}
                    },
                    AstKind::IdentifierReference(name) => {
                        let above = one.nodes.semantic.nodes().parent_node(id).kind();
                        let called = matches!(above, AstKind::CallExpression(call) if call.callee.span() == name.span);
                        let listed = matches!(
                            above,
                            AstKind::ExportSpecifier(_) | AstKind::ExportDefaultDeclaration(_)
                        );
                        if !called && !listed {
                            found.entry(name.name.as_str()).or_default().push((file, id));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.calls = Some(found);
    }

    fn name_of(&self, function: At) -> Option<&'a str> {
        let project = self.project;
        let file = &project.files[function.0];
        if let AstKind::Function(found) = file.kind(function.1)
            && let Some(id) = &found.id
        {
            return Some(id.name.as_str());
        }
        match file.nodes.semantic.nodes().parent_node(function.1).kind() {
            AstKind::VariableDeclarator(declarator) => {
                declarator.id.get_binding_identifier().map(|id| id.name.as_str())
            }
            AstKind::MethodDefinition(method) => key(&method.key),
            AstKind::ObjectProperty(property) => key(&property.key),
            AstKind::AssignmentExpression(assignment) => match &assignment.left {
                AssignmentTarget::StaticMemberExpression(member) => Some(member.property.name.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// What every caller of a function hands it at this place.
    fn callers_give(&mut self, function: At, index: usize) -> Value {
        let Some(name) = self.name_of(function) else {
            return Value::Unknown;
        };
        self.index();
        let found = self
            .calls
            .as_ref()
            .and_then(|calls| calls.get(name))
            .cloned()
            .unwrap_or_default();
        let project = self.project;
        let mut value = Value::Nothing;
        let mut called = false;
        for at in found {
            match project.files[at.0].kind(at.1) {
                AstKind::CallExpression(call) => {
                    let callee = match bare(&call.callee) {
                        Expression::StaticMemberExpression(member) => {
                            let object = self.eval(at.0, &member.object);
                            self.member(object, name)
                        }
                        other => self.eval(at.0, other),
                    };
                    if callee != Value::Function(function) {
                        continue;
                    }
                    called = true;
                    let spread = call.arguments.iter().take(index + 1).any(|one| one.is_spread());
                    let given = argument(&call.arguments, index);
                    value = value.join(match given {
                        _ if spread => Value::Unknown,
                        Some(given) => self.eval(at.0, given).awaited(),
                        None => Value::Nothing,
                    });
                }
                AstKind::IdentifierReference(reference) => {
                    let symbol = project.files[at.0].nodes.symbol(reference);
                    if symbol.is_some_and(|symbol| self.name(at.0, symbol) == Value::Function(function)) {
                        return Value::Unknown;
                    }
                }
                _ => {}
            }
        }
        if called { value } else { Value::Unknown }
    }
}
