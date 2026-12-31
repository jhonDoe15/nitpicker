//! What is done to a schema or a model after it was made.
use super::{Field, Shape};
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{argument, object, property, string};
use crate::typescript::row_changes::values::{Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression};
use oxc_semantic::NodeId;

const ASSOCIATIONS: [&str; 4] = ["hasMany", "hasOne", "belongsTo", "belongsToMany"];
const HOOK_METHODS: [&str; 2] = ["pre", "plugin"];

fn lower_first(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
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
        let known = [
            "add",
            "virtual",
            "set",
            "loadClass",
            "discriminator",
            "method",
            "methods",
        ];
        if !(known.contains(&method) || HOOK_METHODS.contains(&method) || ASSOCIATIONS.contains(&method)) {
            return;
        }
        match self.eval(file, &member.object) {
            Value::Schema(at) => {
                let shape = self.schema_shape(at);
                let mut changed = std::mem::take(&mut self.world.shapes[shape]);
                changed.files.insert(file);
                self.change_schema(file, call, method, &mut changed);
                self.world.shapes[shape] = changed;
            }
            Value::Imported(Library::Mongoose, _) if method == "plugin" => self.world.global_plugin = true,
            Value::Imported(Library::Mongoose, _) if method == "set" => self.global_set(file, call),
            Value::Model { model, .. } if ASSOCIATIONS.contains(&method) => self.associate(file, model, call, method),
            Value::Class(at) if ASSOCIATIONS.contains(&method) => {
                if let Some(core) = self.sequelize_class(at, 0) {
                    let model = self.class_model(at, Library::Sequelize, core);
                    self.associate(file, model, call, method);
                }
            }
            Value::Model { model, .. } if method == "discriminator" => {
                let shape = self.world.models[model].shape;
                self.world.shapes[shape].open_fields = true;
            }
            _ => {}
        }
    }

    fn global_set(&mut self, file: usize, call: &'a CallExpression<'a>) {
        let option = argument(&call.arguments, 0).and_then(string);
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

    fn change_schema(&mut self, file: usize, call: &'a CallExpression<'a>, method: &str, shape: &mut Shape) {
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
            "virtual" => {
                if let Some(name) = first.and_then(string) {
                    shape.fields.insert(name.to_string(), Field::Virtual);
                }
            }
            "plugin" => shape.open_all = true,
            "loadClass" | "discriminator" => shape.open_fields = true,
            "set" => match (first.and_then(string), second) {
                (Some("toJSON"), Some(options)) => self.transform(file, options, shape),
                (Some("strict"), Some(value)) => {
                    shape.loose = !crate::typescript::row_changes::values::syntax::is_true(value)
                }
                (Some("timestamps"), Some(value)) => shape.timestamps = super::schema::timestamps(value),
                _ => {}
            },
            "pre" => self.find_hook(file, call, shape),
            "method" if first.and_then(string) == Some("toJSON") => {
                if let Some(function) = second.and_then(|second| self.function_of(file, second)) {
                    self.removed(function, None, &mut shape.unsent);
                }
            }
            _ => {}
        }
    }

    /// A `find` hook that makes the query lean.
    fn find_hook(&mut self, file: usize, call: &'a CallExpression<'a>, shape: &mut Shape) {
        let text = self.project.files[file].parsed.text;
        let Some(which) = argument(&call.arguments, 0) else {
            return;
        };
        if !super::schema::mentions(text, which, "find") {
            return;
        }
        if call
            .arguments
            .iter()
            .filter_map(|a| a.as_expression())
            .any(|a| super::schema::mentions(text, a, ".lean("))
        {
            shape.lean = true;
        }
    }

    fn replaced(&mut self, file: usize, assignment: &'a AssignmentExpression<'a>) {
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return;
        };
        if member.property.name != "toJSON" {
            return;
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
        if let Some(shape) = shape
            && let Some(function) = self.function_of(file, &assignment.right)
        {
            let mut unsent = std::mem::take(&mut self.world.shapes[shape].unsent);
            self.removed(function, None, &mut unsent);
            self.world.shapes[shape].unsent = unsent;
            self.world.shapes[shape].files.insert(file);
        }
    }

    fn associate(&mut self, file: usize, source: usize, call: &'a CallExpression<'a>, method: &str) {
        let Some(target) = argument(&call.arguments, 0) else {
            return;
        };
        let target = match self.eval(file, target) {
            Value::Model { model, .. } => model,
            Value::Class(at) => match self.sequelize_class(at, 0) {
                Some(core) => self.class_model(at, Library::Sequelize, core),
                None => return,
            },
            _ => {
                let shape = self.world.models[source].shape;
                self.world.shapes[shape].open_fields = true;
                return;
            }
        };
        let options = argument(&call.arguments, 1).and_then(|options| self.spelled(file, options));
        let option = |name: &str| options.and_then(|(_, found)| property(found, name));
        let alias = option("as").and_then(string).map(str::to_string);
        let many = matches!(method, "hasMany" | "belongsToMany");
        let target_name = lower_first(&self.world.models[target].name);
        let plural = if many {
            format!("{target_name}s")
        } else {
            target_name.clone()
        };
        let shape = self.world.models[source].shape;
        let name = alias.clone().unwrap_or(plural);
        self.world.shapes[shape]
            .fields
            .insert(name, Field::Association { model: target, many });
        let (holder, owner) = if method == "belongsTo" {
            (source, alias.unwrap_or(target_name))
        } else if method == "belongsToMany" {
            return;
        } else {
            (target, lower_first(&self.world.models[source].name))
        };
        let given = option("foreignKey").and_then(|key| {
            string(key).or_else(|| object(key).and_then(|found| property(found, "name")).and_then(string))
        });
        let key = given.map_or_else(|| format!("{owner}Id"), str::to_string);
        let shape = self.world.models[holder].shape;
        self.world.shapes[shape].fields.entry(key).or_insert(Field::Leaf);
    }
}
