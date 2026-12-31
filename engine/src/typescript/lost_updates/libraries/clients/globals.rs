//! Calls of packages and of the language, classes, and what runs when a lazy query is awaited.
use super::classes::table_of_class;
use super::declare::database_of_import;
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::ir::{Class, Kind, Node, Stmt};
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::{Client, Derived, Library, Value};
use std::rc::Rc;
use std::sync::Arc;

impl Machine<'_> {
    pub fn global_call(&mut self, path: &str, values: Vec<Value>, at: u32) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match path {
            "Promise.all" | "Promise.allSettled" => self.settle(first),
            "Number" | "parseInt" | "parseFloat" | "BigInt" | "Math.floor" | "Math.round" | "Math.abs"
            | "Math.ceil" | "Math.trunc" | "Number.parseFloat" | "Number.parseInt" => first,
            "Math.max" | "Math.min" => {
                let joined = values
                    .into_iter()
                    .fold(Value::Unknown, |found, next| self.either(found, next));
                match self.parts(&joined) {
                    Some(found) if found.parts.iter().any(|part| part.summed) => {
                        Self::derived(Derived { clamped: true, ..found })
                    }
                    _ => joined,
                }
            }
            "require" => first
                .text()
                .map_or(Value::Unknown, |source| Value::Package(source.into(), "*".into())),
            _ => {
                let name = path.rsplit('.').next().unwrap_or(path);
                let _ = at;
                self.unseen(name, values)
            }
        }
    }

    pub fn construct(&mut self, callee: &Node, arguments: &[Node]) -> Value {
        let found = self.eval(callee);
        let values: Vec<Value> = arguments.iter().map(|argument| self.eval(argument)).collect();
        match found {
            Value::Package(source, path) => self.new_of(&source, &path, &values),
            Value::Handle(client, table) => self.fresh(&client, Some(table)),
            Value::Class(file, class) => match self.client_class(file, &class) {
                Some(client) => client,
                None => self.instance(file, &class),
            },
            _ => Value::Unknown,
        }
    }

    pub fn tagged(&mut self, at: u32, tag: &Node, texts: &[String], holes: &[Node]) -> Value {
        let (receiver, name) = match &tag.kind {
            Kind::Member(object, name) => (self.eval(object), name.as_str()),
            _ => (self.eval(tag), ""),
        };
        let values: Vec<Value> = holes.iter().map(|hole| self.eval(hole)).collect();
        let values: Vec<Value> = values.into_iter().map(|value| self.placed(value, at, true)).collect();
        match receiver {
            Value::Client(client) if matches!(client.library, Library::Sql | Library::Prisma) => {
                if client.library == Library::Prisma && !matches!(name, "$queryRaw" | "$executeRaw") {
                    return Value::Unknown;
                }
                self.statement_of(&client, &texts.join("\u{1}"), &values, at)
            }
            Value::Package(_, path) if name == "sql" || path.ends_with("sql") => {
                Value::Sql(texts.join("\u{1}").into(), Rc::new(values))
            }
            _ => Value::Unknown,
        }
    }

    /// Runs a query that is only built so far.
    pub fn settle(&mut self, value: Value) -> Value {
        self.settle_within(value, 0)
    }

    /// Lists that hold one another over and over are followed only so far.
    fn settle_within(&mut self, value: Value, depth: usize) -> Value {
        match value {
            Value::Builder(builder) => self.execute(&builder),
            Value::List(items)
                if depth < 4
                    && items
                        .iter()
                        .any(|item| matches!(item, Value::Builder(_) | Value::List(_))) =>
            {
                let items = items
                    .iter()
                    .map(|item| self.settle_within(item.clone(), depth + 1))
                    .collect();
                Value::List(Rc::new(items))
            }
            other => other,
        }
    }

    pub fn class_at(&self, file: usize, at: usize) -> Option<Arc<Class>> {
        let body = &self.project.modules[file].body;
        body.iter().find_map(|statement| match statement {
            Stmt::Class(class) if Arc::as_ptr(class) as usize == at => Some(class.clone()),
            _ => None,
        })
    }

    /// A class that is a database client itself, as `class PrismaService extends PrismaClient`.
    pub fn client_class(&mut self, file: usize, class: &Class) -> Option<Value> {
        let parent = class.parent.as_deref()?;
        let outer = std::mem::replace(&mut self.file, file);
        let found = self.lookup(parent);
        self.file = outer;
        match found {
            Value::Package(source, path) if &*path == "PrismaClient" || source.contains("prisma") => {
                Some(self.client(Library::Prisma, self.prisma_database()))
            }
            _ => None,
        }
    }

    pub fn instance(&mut self, file: usize, class: &Class) -> Value {
        match self.client_class(file, class) {
            Some(client) => client,
            None => {
                let body = &self.project.modules[file].body;
                let found = body.iter().find_map(|statement| match statement {
                    Stmt::Class(known) if known.name == class.name => Some(known.clone()),
                    _ => None,
                });
                found.map_or(Value::Unknown, |class| Value::Instance(file, class))
            }
        }
    }

    pub fn class_method(&mut self, file: usize, class: &Arc<Class>, name: &str, values: Vec<Value>) -> Value {
        let is_model = class.parent.as_deref() == Some("Model");
        if is_model {
            if name == "init" {
                return Value::Unknown;
            }
            if let Some(Value::Handle(client, table)) = self.model_class(file, class) {
                return self.model(client, table, name, values);
            }
        }
        match self.method_of(file, class, name) {
            Some(closure) => self.invoke(&closure, values),
            None => self.unseen(name, values),
        }
    }

    /// The value of `this.name` in a method: what is injected or declared.
    pub fn property(&mut self, file: usize, class: &Class, name: &str) -> Value {
        let outer = std::mem::replace(&mut self.file, file);
        let saved = std::mem::replace(&mut self.scopes, vec![Default::default()]);
        let found = self.declared_property(class, name);
        let found = found.unwrap_or_else(|| match self.method_of(file, class, name) {
            Some(closure) => Value::Function(Rc::new(closure)),
            None => Value::Unknown,
        });
        self.scopes = saved;
        self.file = outer;
        found
    }

    fn declared_property(&mut self, class: &Class, name: &str) -> Option<Value> {
        let constructor = class.methods.iter().find(|method| method.name == "constructor");
        let param = constructor.and_then(|constructor| {
            constructor.params.iter().find(|param| {
                matches!(&param.pattern, crate::typescript::lost_updates::ir::Pattern::Name(known) if known == name)
                    && (param.is_property || !param.decorators.is_empty())
            })
        });
        if let Some(param) = param {
            return Some(self.injected(&param.of, &param.decorators));
        }
        let property = class.properties.iter().find(|property| property.name == name)?;
        Some(match &property.value {
            Some(value) => self.eval(value),
            None => self.injected(&property.of, &property.decorators),
        })
    }

    /// The database that the project's own data source names.
    pub fn typeorm_database(&mut self) -> Database {
        let project = self.project;
        for (file, module) in project.modules.iter().enumerate() {
            for statement in &module.body {
                let Stmt::Let(_, Some(value)) = statement else { continue };
                let Kind::New(callee, arguments) = &value.kind else {
                    continue;
                };
                if !matches!(&callee.kind, Kind::Name(name) if name == "DataSource") {
                    continue;
                }
                let outer = std::mem::replace(&mut self.file, file);
                let options = arguments.first().map(|options| self.eval(options));
                self.file = outer;
                if let Some(Value::Text(kind)) = options.as_ref().and_then(|options| options.get("type")) {
                    return crate::typescript::lost_updates::project::databases::provider(kind);
                }
            }
        }
        for module in &project.modules {
            for import in &module.imports {
                let database = database_of_import(&import.source);
                if database != Database::Unknown {
                    return database;
                }
            }
        }
        Database::Unknown
    }

    pub fn repository_of(&mut self, entity: &Value) -> Value {
        let database = self.typeorm_database();
        match (self.client(Library::TypeOrm, database), entity) {
            (Value::Client(client), Value::Class(file, class)) => Value::Handle(client, table_of_class(*file, class)),
            (Value::Client(client), Value::Table(table)) => Value::Handle(client, table.clone()),
            _ => Value::Unknown,
        }
    }

    pub fn entity_table(&mut self, entity: &Value) -> Option<Rc<crate::typescript::lost_updates::value::Table>> {
        match entity {
            Value::Class(file, class) => Some(table_of_class(*file, class)),
            Value::Table(table) => Some(table.clone()),
            _ => None,
        }
    }

    pub fn with_tx(client: &Rc<Client>, tx: Option<usize>) -> Value {
        Value::Client(Rc::new(Client {
            tx,
            ..(**client).clone()
        }))
    }
}
