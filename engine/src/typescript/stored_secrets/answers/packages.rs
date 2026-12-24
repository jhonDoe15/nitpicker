//! What the functions of packages and of the language do with what they are given.
use super::{Answering, Entry};
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::models::{Model, tables};
use crate::typescript::stored_secrets::value::{Library, Responder, Value};
use crate::typescript::syntax::Node;

impl Machine<'_> {
    pub fn package(
        &mut self,
        frame: &mut Frame,
        source: &str,
        path: &str,
        nodes: &[Node],
        arguments: &[Value],
    ) -> Option<Value> {
        let name = path.rsplit('.').next().unwrap_or(path);
        let first = arguments.first().cloned().unwrap_or(Value::Unknown);
        if source.is_empty() {
            return self.global(frame, path, nodes, arguments);
        }
        if let Some(found) = self.declaration(source, name, nodes, arguments) {
            return Some(found);
        }
        Some(match (source, name) {
            (_, "json") if path.ends_with("NextResponse.json") => {
                nodes.first().map_or(Value::Unknown, |node| self.answer(frame, node))
            }
            ("jsonwebtoken", "sign") => self.signed(frame, nodes),
            ("next-auth/providers/credentials", _) => first,
            (_, "sign" | "signAsync") if path.starts_with("JwtService.") => self.signed(frame, nodes),
            (_, "omit") if source.starts_with("lodash") => self.omitted(&first, arguments.get(1..).unwrap_or_default()),
            (_, "pick") if source.starts_with("lodash") => self.picked(&first, arguments.get(1..).unwrap_or_default()),
            ("class-transformer", "plainToInstance" | "plainToClass" | "instanceToPlain" | "classToPlain") => {
                self.transformed(frame, name, arguments)
            }
            ("zod", _) => self.zod_builder(name, arguments),
            ("http" | "node:http" | "https" | "node:https", "createServer") => {
                if let Some(Value::Function(closure)) = arguments.last() {
                    let request = self.heap.record(Vec::new());
                    let request = match request {
                        Value::Ref(id) => Value::Request(id),
                        other => other,
                    };
                    let arguments = vec![request, Value::Responder(Responder::Express)];
                    let answering = Answering::default();
                    self.enqueue(Entry {
                        closure: closure.clone(),
                        arguments,
                        answers: false,
                        answering,
                    });
                }
                Value::Unknown
            }
            ("next/headers", "cookies") => Value::Responder(Responder::Cookies),
            (_, "json" | "data" | "defer") if source.contains("remix") || source.contains("react-router") => first,
            ("next/server", "json") => nodes.first().map_or(Value::Unknown, |node| self.answer(frame, node)),
            _ => return None,
        })
    }

    fn signed(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        if let Some(node) = nodes.first() {
            self.token(frame, node);
        }
        Value::Unknown
    }

    fn global(&mut self, frame: &mut Frame, path: &str, nodes: &[Node], arguments: &[Value]) -> Option<Value> {
        let first = arguments.first().cloned().unwrap_or(Value::Unknown);
        Some(match path {
            "JSON.stringify" => self.copy(&first, true, 0),
            "JSON.parse" | "Promise.resolve" | "Object.freeze" => first,
            "structuredClone" => self.copy(&first, false, 0),
            "Promise.all" | "Promise.allSettled" => first,
            "Response.json" | "NextResponse.json" => {
                nodes.first().map_or(Value::Unknown, |node| self.answer(frame, node))
            }
            "Object.assign" => {
                let sources: Vec<Value> = arguments.iter().skip(1).cloned().collect();
                for source in sources {
                    for (name, value) in self.entries(&source).unwrap_or_default() {
                        self.put(&first, &name, value);
                    }
                }
                first
            }
            "Reflect.deleteProperty" => {
                let key = arguments.get(1).cloned().unwrap_or(Value::Unknown);
                self.delete_key(&first, &key);
                Value::Unknown
            }
            _ => return None,
        })
    }

    /// Calls that declare a model or a table.
    fn declaration(&mut self, source: &str, name: &str, nodes: &[Node], arguments: &[Value]) -> Option<Value> {
        match (source, name) {
            ("mongoose", "model") => self.mongoose_model(arguments),
            (_, "pgTable" | "mysqlTable" | "sqliteTable") => {
                let key = format!("table#{}", self.models.all().len());
                self.models.add(tables::table(&key, Library::Drizzle, nodes.get(1)));
                Some(Value::Model(key))
            }
            (_, "relations") if source.starts_with("drizzle") => {
                if let Some(Value::Model(table)) = arguments.first() {
                    let found = nodes.get(1).map(tables::relations).unwrap_or_default();
                    if let Some(model) = self.models.find_mut(Library::Drizzle, table) {
                        model.relations.extend(found);
                    }
                }
                Some(Value::Unknown)
            }
            (_, "getTableColumns") if source.starts_with("drizzle") => {
                let Some(Value::Model(table)) = arguments.first() else {
                    return Some(Value::Unknown);
                };
                let model: Option<Model> = self.models.find(Library::Drizzle, table).cloned();
                let columns = model.into_iter().flat_map(|model| model.columns);
                let fields = columns
                    .map(|column| (column.name.clone(), Value::Column(table.clone(), column.name)))
                    .collect();
                Some(self.heap.record(fields))
            }
            _ => None,
        }
    }

    /// `schema.set('toJSON', ...)`, `schema.plugin(x)`, `sequelize.define(...)` and `User.init(...)`.
    pub fn declaring_method(
        &mut self,
        frame: &mut Frame,
        object: &Node,
        receiver: &Value,
        name: &str,
        nodes: &[Node],
    ) -> Option<Value> {
        let schema = matches!(receiver, Value::Model(key) if key.starts_with("schema#") || self.is_schema(key));
        match (name, receiver) {
            ("plugin", Value::Model(key)) if schema => {
                let key = self.named.get(key).cloned().unwrap_or_else(|| key.clone());
                if let Some(model) = self.models.find_mut(Library::Mongoose, &key) {
                    model.opaque = true;
                }
                Some(Value::Unknown)
            }
            ("set", Value::Model(key)) if schema => {
                let arguments = self.arguments_list(frame, nodes);
                if matches!(arguments.first(), Some(Value::Text(option)) if &**option == "toJSON") {
                    let transform = arguments.get(1).and_then(|options| self.entry(options, "transform"));
                    if let Some(transform) = transform {
                        self.written_by(key, &transform, true);
                    }
                }
                Some(Value::Unknown)
            }
            ("define", _) if nodes.len() >= 2 => {
                let arguments = self.arguments_list(frame, nodes);
                let Some(Value::Text(model)) = arguments.first() else {
                    return Some(Value::Unknown);
                };
                let model = model.to_string();
                let mut declared = tables::table(&model, Library::Sequelize, nodes.get(1));
                tables::hide_by_default(&mut declared, nodes.get(2));
                self.models.add(declared);
                Some(Value::Model(model))
            }
            ("init", Value::Class(class, _)) if class.parent.as_deref() == Some("Model") => {
                let model = class.name.clone();
                let mut declared = tables::table(&model, Library::Sequelize, nodes.first());
                tables::hide_by_default(&mut declared, nodes.get(1));
                self.models.add(declared);
                if let crate::typescript::syntax::Kind::Name(variable) = &object.kind {
                    self.assign(frame, variable, Value::Model(model));
                }
                Some(Value::Unknown)
            }
            _ => None,
        }
    }

    fn is_schema(&self, key: &str) -> bool {
        self.models.find(Library::Mongoose, key).is_some() && self.named.values().any(|name| name == key)
    }

    fn arguments_list(&mut self, frame: &mut Frame, nodes: &[Node]) -> Vec<Value> {
        nodes.iter().map(|node| self.eval(frame, node)).collect()
    }

    fn mongoose_model(&mut self, arguments: &[Value]) -> Option<Value> {
        let [Value::Text(name), Value::Model(schema), ..] = arguments else {
            return Some(Value::Unknown);
        };
        let name = name.to_string();
        let key = self.named.get(schema).cloned().unwrap_or_else(|| schema.clone());
        if let Some(model) = self.models.find_mut(Library::Mongoose, &key) {
            model.name.clone_from(&name);
            self.named.insert(schema.clone(), name.clone());
        }
        Some(Value::Model(name))
    }
}
