//! How models come out of calls and of `new`.
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::models::{Model, Shape};
use crate::typescript::row_changes::values::syntax::{argument, bare, is_false, object, property, string};
use crate::typescript::row_changes::values::{At, Doc, Library, Selection, Value};
use oxc_ast::ast::{CallExpression, Expression, NewExpression};

impl<'a> Flow<'_, 'a> {
    fn model_of(&mut self, file: usize, shape: usize, name: &str, library: Library, at: At) -> usize {
        if let Some(model) = self.world.model_at.get(&at) {
            return *model;
        }
        let core = self.project.files[file].parsed.text.contains("@sequelize/core");
        let model = self.world.add_model(Model {
            name: name.to_string(),
            library,
            core,
            shape,
        });
        self.world.model_at.insert(at, model);
        model
    }

    pub(super) fn named_model(&mut self, file: usize, call: &'a CallExpression<'a>) -> Value {
        let name = argument(&call.arguments, 0).and_then(string);
        let found = match argument(&call.arguments, 1) {
            Some(schema) => match self.eval(file, schema) {
                Value::Schema(at) => {
                    let shape = self.schema_shape(at);
                    let at = (file, call.node_id.get());
                    Some(self.model_of(file, shape, name.unwrap_or_default(), Library::Mongoose, at))
                }
                _ => None,
            },
            None => name.and_then(|name| self.world.named(name, Some(Library::Mongoose))),
        };
        found.map_or(Value::Unknown, |model| Value::Model {
            model,
            selection: Selection::default(),
        })
    }

    pub(super) fn class_made(&mut self, file: usize, call: &'a CallExpression<'a>) -> Value {
        let class = argument(&call.arguments, 0).map(|class| self.eval(file, class));
        let Some(Value::Class(class)) = class else {
            return Value::Unknown;
        };
        let model = self.class_model(class, Library::Mongoose, false);
        let shape = self.world.models[model].shape;
        if matches!(bare(&call.callee), Expression::Identifier(_)) {
            Value::Model {
                model,
                selection: Selection::default(),
            }
        } else {
            Value::Schema(self.schema_of(shape, (file, call.node_id.get())))
        }
    }

    /// A schema made by a call stands under the call's place.
    fn schema_of(&mut self, shape: usize, at: At) -> At {
        self.world.schema_at.insert(at, shape);
        at
    }

    pub(super) fn defined(&mut self, file: usize, call: &'a CallExpression<'a>, raw: bool) -> Value {
        let at = (file, call.node_id.get());
        if let Some(model) = self.world.model_at.get(&at).copied() {
            return Value::Model {
                model,
                selection: Selection::default(),
            };
        }
        let name = argument(&call.arguments, 0).and_then(string);
        let Some(attributes) = argument(&call.arguments, 1) else {
            return Value::Unknown;
        };
        let shape = self.world.add_shape(Shape::default());
        let model = self.model_of(file, shape, name.unwrap_or_default(), Library::Sequelize, at);
        let mut built = Shape {
            lean: raw,
            ..Shape::default()
        };
        self.columns(file, attributes, &mut built);
        if let Some(options) = argument(&call.arguments, 2) {
            self.model_options(file, options, &mut built);
        }
        self.world.shapes[shape] = built;
        Value::Model {
            model,
            selection: Selection::default(),
        }
    }

    pub fn made(&mut self, file: usize, made: &'a NewExpression<'a>) -> Value {
        match self.eval(file, &made.callee) {
            Value::Imported(Library::Mongoose, name) if &*name == "Schema" => Value::Schema((file, made.node_id.get())),
            Value::Imported(Library::Sequelize, name) if &*name == "Sequelize" || &*name == "*" => {
                self.world.no_timestamps |= made.arguments.iter().filter_map(|one| one.as_expression()).any(|one| {
                    object(one)
                        .and_then(|options| property(options, "define"))
                        .and_then(object)
                        .and_then(|define| property(define, "timestamps"))
                        .is_some_and(is_false)
                });
                let raw = made.arguments.iter().filter_map(|one| one.as_expression()).any(|one| {
                    object(one)
                        .and_then(|options| property(options, "query"))
                        .and_then(object)
                        .and_then(|options| property(options, "raw"))
                        .is_some_and(|raw| !is_false(raw))
                });
                Value::Connection { raw }
            }
            Value::Model { model, selection } => {
                let mut doc = Doc::of(model);
                doc.selection = selection;
                doc.made = true;
                Value::doc(doc)
            }
            Value::Class(class) => match self.sequelize_class(class, 0) {
                Some(core) => {
                    let mut doc = Doc::of(self.class_model(class, Library::Sequelize, core));
                    doc.made = true;
                    Value::doc(doc)
                }
                None => Value::Instance(class),
            },
            _ => Value::Unknown,
        }
    }
}
