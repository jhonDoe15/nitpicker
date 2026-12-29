//! What a call gives.
mod making;
mod options;
mod query;

use super::Flow;
use crate::typescript::row_changes::values::syntax::{argument, bare, is_true, object, property, string};
use crate::typescript::row_changes::values::{At, Doc, Library, Query, Selection, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, ChainElement, Expression};

const SAME: [&str; 8] = [
    "filter",
    "slice",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "concat",
    "splice",
];
const ONE: [&str; 5] = ["find", "findLast", "at", "pop", "shift"];

fn query(model: usize, selection: Selection, lean: bool) -> Query {
    let mut doc = Doc::of(model);
    doc.selection = selection;
    Query {
        doc,
        many: false,
        lean,
        broken: false,
    }
}

impl<'a> Flow<'_, 'a> {
    pub fn call(&mut self, file: usize, call: &'a CallExpression<'a>) -> Value {
        let callee = bare(&call.callee);
        if let Expression::Identifier(name) = callee
            && name.name == "require"
            && self.project.files[file].nodes.symbol(name).is_none()
        {
            let source = argument(&call.arguments, 0).and_then(string);
            return source.map_or(Value::Unknown, |source| self.from(file, source, None));
        }
        let member = match callee {
            Expression::StaticMemberExpression(member) => Some(member),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => Some(member),
                _ => None,
            },
            _ => None,
        };
        let Some(member) = member else {
            let value = self.eval(file, callee);
            return self.called(file, value, call);
        };
        let method = member.property.name.as_str();
        if let Expression::Identifier(global) = &member.object
            && self.project.files[file].nodes.symbol(global).is_none()
        {
            let first = argument(&call.arguments, 0);
            match (global.name.as_str(), method) {
                ("Promise", "all") => {
                    return first.map_or(Value::Unknown, |first| self.eval(file, first).awaited());
                }
                ("JSON", "parse") => return Value::Plain,
                ("Object", "assign") => {
                    return match first {
                        Some(first) if object(first).is_some() => Value::Plain,
                        Some(first) => self.eval(file, first),
                        None => Value::Unknown,
                    };
                }
                _ => {}
            }
        }
        let object = self.eval(file, &member.object);
        self.method(file, object, method, call)
    }

    fn method(&mut self, file: usize, object: Value, method: &str, call: &'a CallExpression<'a>) -> Value {
        let arguments = &call.arguments;
        match object {
            Value::Imported(Library::Mongoose, _) if method == "model" => self.named_model(file, call),
            Value::Imported(Library::Mongoose, _) if method == "createForClass" => self.class_made(file, call),
            Value::Connection { raw } if method == "define" => self.defined(file, call, raw),
            Value::Unknown if method == "define" => {
                let Expression::StaticMemberExpression(member) = bare(&call.callee) else {
                    return Value::Unknown;
                };
                if self.is_connection(file, &member.object) {
                    self.defined(file, call, false)
                } else {
                    Value::Unknown
                }
            }
            Value::Model { model, selection } => {
                let lean = self.world.shape(model).lean;
                self.on_model(file, query(model, selection, lean), method, arguments)
            }
            Value::Class(class) => {
                if let Value::Function(found) = self.member(Value::Class(class), method) {
                    return self.returned(found);
                }
                match self.sequelize_class(class, 0) {
                    Some(core) => {
                        let model = self.class_model(class, Library::Sequelize, core);
                        let lean = self.world.shape(model).lean;
                        self.on_model(file, query(model, Selection::default(), lean), method, arguments)
                    }
                    None => Value::Unknown,
                }
            }
            Value::Query(found) => {
                let mut changed = (*found).clone();
                let callback = argument(arguments, 0).and_then(|first| self.function_of(file, first));
                match (method, callback) {
                    ("then" | "transform", Some(callback)) => self.returned(callback),
                    ("then" | "transform", None) => Value::Unknown,
                    ("exec", Some(_)) => Value::Unknown,
                    _ => {
                        self.chained(file, &mut changed, method, arguments);
                        Value::Query(changed.into())
                    }
                }
            }
            Value::Doc(doc) => self.on_row(file, doc, method, call),
            Value::List(element) => {
                let callback = argument(arguments, 0).and_then(|first| self.function_of(file, first));
                match method {
                    "map" | "flatMap" => {
                        callback.map_or(Value::Unknown, |callback| Value::list(self.returned(callback)))
                    }
                    "then" => callback.map_or(Value::Unknown, |callback| self.returned(callback)),
                    method if SAME.contains(&method) => Value::List(element),
                    method if ONE.contains(&method) => (*element).clone(),
                    _ => Value::Unknown,
                }
            }
            other => {
                let value = self.member(other, method);
                self.called(file, value, call)
            }
        }
    }

    fn on_row(&mut self, file: usize, doc: std::rc::Rc<Doc>, method: &str, call: &'a CallExpression<'a>) -> Value {
        match method {
            "toObject" | "toJSON" => Value::Plain,
            "get" => {
                let options = argument(&call.arguments, 0);
                let plain = options.is_none_or(|options| {
                    object(options)
                        .and_then(|found| property(found, "plain"))
                        .is_some_and(is_true)
                });
                if plain { Value::Plain } else { Value::Unknown }
            }
            "save" | "reload" | "set" | "$set" | "depopulate" | "markModified" => Value::Doc(doc),
            "populate" => {
                let mut found = Query {
                    doc: (*doc).clone(),
                    many: false,
                    lean: false,
                    broken: false,
                };
                self.chained(file, &mut found, method, &call.arguments);
                Value::doc(found.doc)
            }
            method => match self.row_method(doc.model, method) {
                Some(found) => self.returned(found),
                None => Value::Unknown,
            },
        }
    }

    /// The function a model gives its rows under this name.
    fn row_method(&mut self, model: usize, name: &str) -> Option<At> {
        let shape = self.world.models[model].shape;
        let project = self.project;
        for (file, found) in project.files.iter().enumerate() {
            if !self.world.shapes[shape].files.contains(&file) {
                continue;
            }
            for (_, kind) in found.all() {
                match kind {
                    AstKind::MethodDefinition(method)
                        if !method.r#static
                            && crate::typescript::row_changes::values::syntax::key(&method.key) == Some(name) =>
                    {
                        return Some((file, method.value.node_id.get()));
                    }
                    AstKind::AssignmentExpression(assignment) => {
                        let oxc_ast::ast::AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
                            continue;
                        };
                        if member.property.name != name {
                            continue;
                        }
                        let Expression::StaticMemberExpression(owner) = &member.object else {
                            continue;
                        };
                        if matches!(owner.property.name.as_str(), "methods" | "prototype") {
                            return self.function_of(file, &assignment.right);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn called(&mut self, file: usize, value: Value, call: &'a CallExpression<'a>) -> Value {
        match value {
            Value::Function(found) => self.returned(found),
            Value::Imported(Library::Mongoose, name) if &*name == "model" => self.named_model(file, call),
            Value::Imported(Library::Mongoose, name) if &*name == "getModelForClass" => self.class_made(file, call),
            _ => Value::Unknown,
        }
    }

    /// What a function of the project returns.
    pub fn returned(&mut self, at: At) -> Value {
        let project = self.project;
        let file = &project.files[at.0];
        let region = oxc_span::GetSpan::span(&file.kind(at.1));
        if let AstKind::ArrowFunctionExpression(arrow) = file.kind(at.1)
            && let Some(body) = arrow.get_expression()
        {
            return self.eval(at.0, body);
        }
        let mut value = Value::Nothing;
        for (id, kind) in file.nodes.within(region).collect::<Vec<_>>() {
            if let AstKind::ReturnStatement(found) = kind
                && file.nodes.function(id) == Some(at.1)
                && let Some(argument) = &found.argument
            {
                value = value.join(self.eval(at.0, argument));
            }
        }
        value
    }
}
