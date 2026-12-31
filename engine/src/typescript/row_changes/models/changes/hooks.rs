//! What is done to one schema or model: fields added, `toJSON` replaced, hooks and methods given.
use super::takes_hook;
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::models::{Field, Shape};
use crate::typescript::row_changes::values::syntax::{argument, bare, entries, is_true, object, string};
use crate::typescript::row_changes::values::{Library, Value};
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression};
use oxc_span::GetSpan;

impl<'a> Flow<'_, 'a> {
    /// Applies what one file does to a shape.
    pub(super) fn change(&mut self, file: usize, shape: usize, change: impl FnOnce(&mut Self, &mut Shape)) {
        let mut changed = std::mem::take(&mut self.world.shapes[shape]);
        changed.files.insert(file);
        change(self, &mut changed);
        self.world.shapes[shape] = changed;
    }

    pub(super) fn global_set(&mut self, file: usize, call: &'a CallExpression<'a>) {
        let option = argument(&call.arguments, 0).and_then(string);
        if option == Some("strict") {
            self.world.loose |= argument(&call.arguments, 1).is_none_or(|value| !is_true(value));
        }
        if option != Some("toJSON") {
            return;
        }
        let mut read = Shape::default();
        match argument(&call.arguments, 1) {
            Some(options) => self.transform(file, options, &mut read),
            None => read.all_unsent = true,
        }
        self.world.all_global_unsent |= read.all_unsent;
        self.world.global_unsent.extend(read.unsent);
    }

    pub(super) fn change_schema(&mut self, file: usize, call: &'a CallExpression<'a>, method: &str, shape: &mut Shape) {
        let first = argument(&call.arguments, 0);
        let second = argument(&call.arguments, 1);
        match method {
            "add" => match first.and_then(|first| self.spelled(file, first)) {
                Some((file, added)) => {
                    let fields = self.fields(file, added, shape, "");
                    shape.fields.extend(fields);
                }
                None => shape.open_fields = true,
            },
            "virtual" => match first.and_then(string) {
                Some(name) => {
                    shape.fields.insert(name.to_string(), Field::Virtual);
                }
                None => shape.open_fields = true,
            },
            "alias" => shape.open_fields = true,
            "path" => match (first.and_then(string), second) {
                (Some(name), Some(_)) => {
                    shape.fields.entry(name.to_string()).or_insert(Field::Free);
                }
                (Some(name), None) if self.project.files[file].parsed.text.contains("select(false)") => {
                    shape.unsent.insert(name.to_string());
                }
                _ => {}
            },
            "plugin" => shape.open_all = true,
            "loadClass" | "discriminator" => shape.open_fields = true,
            "set" => match (first.and_then(string), second) {
                (Some("toJSON"), Some(options)) => self.transform(file, options, shape),
                (Some("strict"), Some(value)) => shape.loose = !is_true(value),
                (Some("timestamps"), Some(value)) => {
                    shape.timestamps = crate::typescript::row_changes::models::schema::timestamps(value)
                }
                _ => {}
            },
            "method" => match (first.and_then(string), second) {
                (Some("toJSON"), Some(function)) => self.own_to_json(file, function, shape),
                (Some(_), Some(function)) => self.hook(file, function, shape),
                _ => first.into_iter().for_each(|given| self.methods(file, given, shape)),
            },
            method if takes_hook(method) => self.change_model(file, call, method, shape),
            _ => {}
        }
    }

    pub(super) fn replaced(&mut self, file: usize, assignment: &'a AssignmentExpression<'a>) {
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return;
        };
        let name = member.property.name.as_str();
        if name == "methods"
            && let Value::Schema(at) = self.eval(file, &member.object)
        {
            let shape = self.schema_shape(at);
            return self.change(file, shape, |flow, changed| {
                flow.methods(file, &assignment.right, changed)
            });
        }
        let Expression::StaticMemberExpression(owner) = &member.object else {
            return;
        };
        let shape = match self.eval(file, &owner.object) {
            Value::Model { model, .. } if owner.property.name == "prototype" => Some(self.world.models[model].shape),
            Value::Class(at) if owner.property.name == "prototype" => self.sequelize_class(at, 0).map(|core| {
                let model = self.class_model(at, Library::Sequelize, core);
                self.world.models[model].shape
            }),
            Value::Schema(at) if owner.property.name == "methods" => Some(self.schema_shape(at)),
            _ => None,
        };
        let Some(shape) = shape else { return };
        self.change(file, shape, |flow, changed| match name {
            "toJSON" => flow.own_to_json(file, &assignment.right, changed),
            _ => flow.hook(file, &assignment.right, changed),
        });
    }

    fn own_to_json(&mut self, file: usize, value: &'a Expression<'a>, shape: &mut Shape) {
        match self.function_of(file, value) {
            Some(function) => {
                shape.files.insert(function.0);
                shape.all_unsent |= !self.removed(function, None, &mut shape.unsent);
            }
            None => shape.all_unsent = true,
        }
    }

    /// A hook or a method that a Sequelize model is given, or a hook of a Mongoose schema.
    pub(super) fn change_model(&mut self, file: usize, call: &'a CallExpression<'a>, method: &str, shape: &mut Shape) {
        if method == "addScope" {
            let name = argument(&call.arguments, 0).and_then(string);
            shape.all_unsent |= name == Some("defaultScope");
        }
        if !takes_hook(method) {
            return;
        }
        for given in call.arguments.iter().filter_map(|one| one.as_expression()) {
            self.hook(file, given, shape);
        }
        if method == "pre" {
            self.find_hook(file, call, shape);
        }
    }

    /// The methods of an object, or of the module or object that a name stands for.
    pub fn methods(&mut self, file: usize, given: &'a Expression<'a>, shape: &mut Shape) {
        if let Some(found) = object(given) {
            let (found, open) = entries(found);
            shape.hooks_unread |= open;
            for (name, value) in found {
                match name {
                    "toJSON" => self.own_to_json(file, value, shape),
                    _ => self.hook(file, value, shape),
                }
            }
            return;
        }
        match self.eval(file, given) {
            Value::Module(module) => {
                shape.files.insert(module);
            }
            Value::Object((found, _)) => {
                shape.files.insert(found);
            }
            _ => shape.hooks_unread = true,
        }
    }

    /// The file of a function that runs on rows is read with the model's, or the model may read anything.
    pub fn hook(&mut self, file: usize, given: &'a Expression<'a>, shape: &mut Shape) {
        match bare(given) {
            Expression::ObjectExpression(_) => self.methods(file, given, shape),
            Expression::Identifier(_) | Expression::StaticMemberExpression(_) => match self.function_of(file, given) {
                Some(function) => {
                    shape.files.insert(function.0);
                }
                None => shape.hooks_unread = true,
            },
            _ => {}
        }
    }

    /// A `find` hook may make every query lean or leave fields out.
    fn find_hook(&mut self, file: usize, call: &'a CallExpression<'a>, shape: &mut Shape) {
        let text = self.project.files[file].parsed.text;
        let Some(which) = argument(&call.arguments, 0) else {
            return;
        };
        if !crate::typescript::row_changes::models::schema::mentions(text, which, "find") {
            return;
        }
        let Some(given) = call
            .arguments
            .iter()
            .skip(1)
            .filter_map(|one| one.as_expression())
            .next_back()
        else {
            return;
        };
        let Some((found, at)) = self.function_of(file, given) else {
            shape.all_unsent = true;
            return;
        };
        let source = &self.project.files[found];
        let span = source.kind(at).span();
        let body = &source.parsed.text[span.start as usize..span.end as usize];
        shape.lean |= body.contains(".lean(");
        shape.all_unsent |= body.contains("select(") || body.contains("projection");
    }
}
