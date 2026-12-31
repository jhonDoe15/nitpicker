//! What is done to a schema or a model after it was made.
mod associations;
mod hooks;

use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{argument, object, property, string};
use crate::typescript::row_changes::values::{Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::NodeId;

const ASSOCIATIONS: [&str; 4] = ["hasMany", "hasOne", "belongsTo", "belongsToMany"];
const OF_A_SCHEMA: [&str; 10] = [
    "add",
    "virtual",
    "set",
    "loadClass",
    "discriminator",
    "method",
    "plugin",
    "path",
    "alias",
    "addScope",
];

/// Whether a call of this name gives a model or a schema a function that runs on its rows.
fn takes_hook(method: &str) -> bool {
    let timed = |prefix: &str| {
        let rest = method.strip_prefix(prefix);
        rest.is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
    };
    matches!(method, "pre" | "post" | "method" | "addHook") || timed("before") || timed("after")
}

impl<'a> Flow<'_, 'a> {
    /// Builds every model, then applies what else the files do to them.
    pub fn build_models(&mut self) {
        let mut calls = Vec::new();
        for (index, file) in self.project.files.iter().enumerate() {
            for (id, kind) in file.all() {
                match kind {
                    AstKind::CallExpression(call) => calls.push((index, id, call)),
                    AstKind::NewExpression(made) => {
                        let callee = self.eval(index, &made.callee);
                        if matches!(callee, Value::Imported(Library::Mongoose, name) if &*name == "Schema") {
                            self.schema_shape((index, id));
                        }
                    }
                    _ => {}
                }
            }
        }
        for (file, id, call) in &calls {
            if let Expression::StaticMemberExpression(member) = &call.callee {
                match member.property.name.as_str() {
                    "model" | "define" | "createForClass" => {
                        self.value_of((*file, *id));
                    }
                    "init" => self.init(*file, *id, call),
                    _ => {}
                }
            } else if let Expression::Identifier(name) = &call.callee
                && matches!(name.name.as_str(), "model" | "getModelForClass")
            {
                self.value_of((*file, *id));
            }
        }
        for (index, file) in self.project.files.iter().enumerate() {
            for (id, kind) in file.all() {
                if matches!(kind, AstKind::Class(_))
                    && let Some(core) = self.sequelize_class((index, id), 0)
                {
                    self.class_model((index, id), Library::Sequelize, core);
                }
            }
        }
        for (file, _, call) in calls {
            self.changed(file, call);
        }
        for (index, file) in self.project.files.iter().enumerate() {
            for (_, kind) in file.all() {
                if let AstKind::AssignmentExpression(assignment) = kind {
                    self.replaced(index, assignment);
                }
            }
        }
        self.open_unread_classes();
    }

    fn init(&mut self, file: usize, id: NodeId, call: &'a CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let at = match &member.object {
            Expression::ThisExpression(_) | Expression::Super(_) => self.enclosing_class(file, id),
            object => match self.eval(file, object) {
                Value::Class(at) => Some(at),
                _ => None,
            },
        };
        let Some(at) = at else {
            return;
        };
        let Some(core) = self.sequelize_class(at, 0) else {
            return;
        };
        let model = self.class_model(at, Library::Sequelize, core);
        let shape = self.world.models[model].shape;
        let mut built = std::mem::take(&mut self.world.shapes[shape]);
        built.files.insert(file);
        if let Some(attributes) = argument(&call.arguments, 0) {
            self.columns(file, attributes, &mut built);
        }
        if let Some(options) = argument(&call.arguments, 1) {
            self.model_options(file, options, &mut built);
            if let Some(name) = object(options)
                .and_then(|options| property(options, "modelName"))
                .and_then(string)
            {
                self.world.models[model].name = name.to_string();
            }
        }
        self.world.shapes[shape] = built;
    }

    fn changed(&mut self, file: usize, call: &'a CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let method = member.property.name.as_str();
        let associating = ASSOCIATIONS.contains(&method);
        if !(associating || takes_hook(method) || OF_A_SCHEMA.contains(&method)) {
            return;
        }
        match self.eval(file, &member.object) {
            Value::Schema(at) => {
                let shape = self.schema_shape(at);
                self.change(file, shape, |flow, changed| {
                    flow.change_schema(file, call, method, changed)
                });
            }
            Value::Imported(Library::Mongoose, _) if method == "plugin" => self.world.global_plugin = true,
            Value::Imported(Library::Mongoose, _) if method == "set" => self.global_set(file, call),
            Value::Model { model, .. } if associating => self.associate(file, model, call, method),
            Value::Model { model, .. } if method == "discriminator" => {
                let shape = self.world.models[model].shape;
                self.world.shapes[shape].open_fields = true;
            }
            Value::Model { model, .. } => {
                let shape = self.world.models[model].shape;
                self.change(file, shape, |flow, changed| {
                    flow.change_model(file, call, method, changed)
                });
            }
            Value::Class(at) => match self.sequelize_class(at, 0) {
                Some(core) => {
                    let model = self.class_model(at, Library::Sequelize, core);
                    if associating {
                        self.associate(file, model, call, method);
                    } else {
                        let shape = self.world.models[model].shape;
                        self.change(file, shape, |flow, changed| {
                            flow.change_model(file, call, method, changed)
                        });
                    }
                }
                None if associating => self.unfollowed(call),
                None => {}
            },
            _ if associating => self.unfollowed(call),
            _ => {}
        }
    }
}
