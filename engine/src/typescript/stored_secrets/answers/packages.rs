//! What the functions of packages and of the language do with what they are given.
use crate::typescript::stored_secrets::eval::{Frame, Given, Machine, MethodCall};
use crate::typescript::stored_secrets::models::{Model, tables};
use crate::typescript::stored_secrets::state::answering::{Answering, Entry};
use crate::typescript::stored_secrets::value::{Library, Responder, Value};
use crate::typescript::syntax::{Kind, Node};

fn first_of(arguments: &[Value]) -> Value {
    arguments.first().cloned().unwrap_or(Value::Unknown)
}

impl Machine<'_> {
    pub fn package(&mut self, frame: &mut Frame, (source, path): (&str, &str), given: Given) -> Option<Value> {
        let name = path.rsplit('.').next().unwrap_or(path);
        if source.is_empty() {
            return self.global(frame, path, given);
        }
        if let Some(found) = self.declaration((source, name), given) {
            return Some(found);
        }
        self.validation((source, name), given.arguments)
            .or_else(|| self.sender(frame, (source, path), given))
            .or_else(|| self.imported_function((source, name), given.arguments))
    }

    /// The helpers that pick, omit, validate and transform.
    fn validation(&mut self, (source, name): (&str, &str), arguments: &[Value]) -> Option<Value> {
        let rest = arguments.get(1..).unwrap_or_default();
        Some(match (source, name) {
            (_, "omit") if source.starts_with("lodash") => self.omitted(&first_of(arguments), rest),
            (_, "pick") if source.starts_with("lodash") => self.picked(&first_of(arguments), rest),
            ("class-transformer", "plainToInstance" | "plainToClass" | "instanceToPlain" | "classToPlain") => {
                self.transformed(name, arguments)
            }
            ("zod", _) => self.zod_builder(name, arguments),
            _ => return None,
        })
    }

    /// The functions that put what they are given into an answer or a token.
    fn sender(&mut self, frame: &mut Frame, (source, path): (&str, &str), given: Given) -> Option<Value> {
        let name = path.rsplit('.').next().unwrap_or(path);
        Some(match (source, name) {
            (_, "json") if path.ends_with("NextResponse.json") => self.sent(frame, given.nodes),
            ("jsonwebtoken", "sign") => self.signed(frame, given.nodes),
            (_, "sign" | "signAsync") if path.starts_with("JwtService.") => self.signed(frame, given.nodes),
            ("next/server" | "@sveltejs/kit", "json") => self.sent(frame, given.nodes),
            _ => return None,
        })
    }

    fn imported_function(&mut self, (source, name): (&str, &str), arguments: &[Value]) -> Option<Value> {
        Some(match (source, name) {
            ("next-auth/providers/credentials", _) => first_of(arguments),
            ("http" | "node:http" | "https" | "node:https", "createServer") => {
                self.served(arguments);
                Value::Unknown
            }
            ("next/headers", "cookies") => Value::Responder(Responder::Cookies),
            (_, "json" | "data" | "defer") if source.contains("remix") || source.contains("react-router") => {
                first_of(arguments)
            }
            _ => return None,
        })
    }

    /// The listener of `createServer`.
    fn served(&mut self, arguments: &[Value]) {
        let Some(Value::Function(closure)) = arguments.last() else {
            return;
        };
        let request = match self.heap.record(Vec::new()) {
            Value::Ref(id) => Value::Request(id),
            other => other,
        };
        self.enqueue(Entry {
            closure: closure.clone(),
            arguments: vec![request, Value::Responder(Responder::Express)],
            answers: false,
            answering: Answering::default(),
        });
    }

    fn sent(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        nodes.first().map_or(Value::Unknown, |node| self.answer(frame, node))
    }

    fn signed(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        if let Some(node) = nodes.first() {
            self.token(frame, node);
        }
        Value::Unknown
    }

    fn global(&mut self, frame: &mut Frame, path: &str, given: Given) -> Option<Value> {
        let first = first_of(given.arguments);
        Some(match path {
            "JSON.stringify" => self.copy(&first, true, 0),
            "JSON.parse" | "Promise.resolve" | "Object.freeze" | "Promise.all" | "Promise.allSettled" => first,
            "structuredClone" => self.copy(&first, false, 0),
            "Response.json" | "NextResponse.json" => self.sent(frame, given.nodes),
            "Object.assign" => {
                self.assigned(&first, given.arguments);
                first
            }
            "Reflect.deleteProperty" => {
                let key = given.arguments.get(1).cloned().unwrap_or(Value::Unknown);
                self.delete_key(&first, &key);
                Value::Unknown
            }
            _ => return None,
        })
    }

    /// `Object.assign(target, ...sources)`.
    fn assigned(&mut self, target: &Value, arguments: &[Value]) {
        for source in arguments.iter().skip(1) {
            for (name, value) in self.entries(source).unwrap_or_default() {
                self.put(target, &name, &value);
            }
        }
    }

    /// Calls that declare a model or a table.
    fn declaration(&mut self, (source, name): (&str, &str), given: Given) -> Option<Value> {
        let (nodes, arguments) = (given.nodes, given.arguments);
        match (source, name) {
            ("mongoose", "model") => Some(self.mongoose_model(arguments)),
            (_, "pgTable" | "mysqlTable" | "sqliteTable") => {
                let key = format!("table#{}", self.models.all().len());
                self.models.add(tables::table(&key, Library::Drizzle, nodes.get(1)));
                Some(Value::Model(key))
            }
            (_, "relations") if source.starts_with("drizzle") => {
                self.related(arguments, nodes.get(1));
                Some(Value::Unknown)
            }
            (_, "getTableColumns") if source.starts_with("drizzle") => Some(self.table_columns(arguments)),
            _ => None,
        }
    }

    fn related(&mut self, arguments: &[Value], declaration: Option<&Node>) {
        let Some(Value::Model(table)) = arguments.first() else {
            return;
        };
        let found = declaration.map_or_else(Vec::new, tables::relations);
        if let Some(model) = self.models.find_mut(Library::Drizzle, table) {
            for relation in found {
                model.relate(relation);
            }
        }
    }

    fn table_columns(&mut self, arguments: &[Value]) -> Value {
        let Some(Value::Model(table)) = arguments.first() else {
            return Value::Unknown;
        };
        let model: Option<Model> = self.models.find(Library::Drizzle, table).cloned();
        let columns = model.into_iter().flat_map(|model| model.columns);
        let fields = columns
            .map(|column| (column.name.clone(), Value::Column(table.clone(), column.name)))
            .collect();
        self.heap.record(fields)
    }

    /// `schema.set('toJSON', ...)`, `schema.plugin(x)`, `sequelize.define(...)` and `User.init(...)`.
    pub fn declaring_method(&mut self, frame: &mut Frame, receiver: &Value, call: &MethodCall) -> Option<Value> {
        match (call.name, receiver) {
            ("plugin" | "set", Value::Model(key)) if key.starts_with("schema#") || self.is_schema(key) => {
                self.schema_call(frame, key, call);
                Some(Value::Unknown)
            }
            ("define", _) if call.nodes.len() >= 2 => Some(self.defined(frame, call.nodes)),
            ("init", Value::Class(class, _)) if class.parent.as_deref() == Some("Model") => {
                let model = class.name.clone();
                self.declare_table(&model, (call.nodes.first(), call.nodes.get(1)));
                if let Kind::Name(variable) = &call.object.kind {
                    self.assign(frame, variable, Value::Model(model));
                }
                Some(Value::Unknown)
            }
            _ => None,
        }
    }

    fn schema_call(&mut self, frame: &mut Frame, key: &str, call: &MethodCall) {
        if call.name == "plugin" {
            let key = self.named.get(key).map_or(key, String::as_str);
            if let Some(model) = self.models.find_mut(Library::Mongoose, key) {
                model.opaque = true;
            }
            return;
        }
        let arguments = self.arguments(frame, call.nodes);
        if matches!(arguments.first(), Some(Value::Text(option)) if &**option == "toJSON") {
            let transform = arguments.get(1).and_then(|options| self.entry(options, "transform"));
            if let Some(transform) = transform {
                self.written_by(key, &transform, true);
            }
        }
    }

    fn defined(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        let arguments = self.arguments(frame, nodes);
        let Some(Value::Text(model)) = arguments.first() else {
            return Value::Unknown;
        };
        let model = model.to_string();
        self.declare_table(&model, (nodes.get(1), nodes.get(2)));
        Value::Model(model)
    }

    /// A model of Sequelize, from its columns and its options.
    fn declare_table(&mut self, model: &str, (columns, options): (Option<&Node>, Option<&Node>)) {
        let mut declared = tables::table(model, Library::Sequelize, columns);
        tables::hide_by_default(&mut declared, options);
        self.models.add(declared);
    }

    fn is_schema(&self, key: &str) -> bool {
        self.models.find(Library::Mongoose, key).is_some() && self.named.values().any(|name| name == key)
    }

    fn mongoose_model(&mut self, arguments: &[Value]) -> Value {
        let [Value::Text(name), Value::Model(schema), ..] = arguments else {
            return Value::Unknown;
        };
        let name = name.to_string();
        let key = self.named.get(schema).cloned().unwrap_or_else(|| schema.clone());
        if let Some(model) = self.models.find_mut(Library::Mongoose, &key) {
            model.name.clone_from(&name);
            self.named.insert(schema.clone(), name.clone());
        }
        Value::Model(name)
    }
}
