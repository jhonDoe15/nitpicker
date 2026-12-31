//! The tables and clients that classes, decorators and injected types declare.
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::ir::{Class, Kind, Node, Stmt, TypeName};
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::{Client, Library, Table, Value, Version};
use std::rc::Rc;
use std::sync::Arc;

fn decorator<'n>(list: &'n [Node], name: &str) -> Option<&'n [Node]> {
    list.iter().find_map(|decorator| match &decorator.kind {
        Kind::Call(callee, arguments) => {
            matches!(&callee.kind, Kind::Name(known) if known == name).then_some(arguments.as_slice())
        }
        _ => None,
    })
}

fn has_entry(node: &Node, key: &str) -> bool {
    matches!(&node.kind, Kind::Object(entries) if entries.iter().any(|entry| entry.key.as_deref() == Some(key)))
}

/// The table an entity class declares.
pub fn table_of_class(file: usize, class: &Arc<Class>) -> Rc<Table> {
    let mut version = Version::None;
    for property in &class.properties {
        if decorator(&property.decorators, "VersionColumn").is_some() {
            version = Version::TypeOrm;
        }
        if decorator(&property.decorators, "Property")
            .is_some_and(|arguments| arguments.first().is_some_and(|options| has_entry(options, "version")))
            || decorator(&property.decorators, "Version").is_some()
        {
            version = Version::Mikro;
        }
    }
    Rc::new(Table {
        name: class.name.clone(),
        version,
        class: Some((file, Arc::as_ptr(class) as usize)),
        ..Table::default()
    })
}

impl Machine<'_> {
    /// The model that `class X extends Model` and `X.init(…)` declare.
    pub fn model_class(&mut self, file: usize, class: &Class) -> Option<Value> {
        let project = self.project;
        let options = project.modules[file].body.iter().find_map(|statement| {
            let Stmt::Expr(node) = statement else { return None };
            let Kind::Call(callee, arguments) = &node.kind else {
                return None;
            };
            let Kind::Member(object, method) = &callee.kind else {
                return None;
            };
            let own = matches!(&object.kind, Kind::Name(name) if *name == class.name);
            (own && method == "init").then(|| arguments.get(1)).flatten()
        })?;
        let outer = std::mem::replace(&mut self.file, file);
        let options = self.eval(options);
        self.file = outer;
        let Some(Value::Client(client)) = options.get("sequelize") else {
            return None;
        };
        let version = match options.get("version") {
            Some(value) if value.is_true() => Version::Sequelize,
            None if client.versioned => Version::Sequelize,
            _ => Version::None,
        };
        let table = Rc::new(Table {
            name: class.name.clone(),
            version,
            ..Table::default()
        });
        Some(Value::Handle(client.clone(), table))
    }

    pub fn defined_model(&mut self, client: Rc<Client>, values: &[Value]) -> Value {
        let name = values.first().and_then(Value::text).unwrap_or_default();
        let versioned = values
            .get(2)
            .and_then(|options| options.get("version"))
            .is_some_and(Value::is_true);
        let table = Rc::new(Table {
            name: name.to_string(),
            version: if versioned || client.versioned {
                Version::Sequelize
            } else {
                Version::None
            },
            ..Table::default()
        });
        Value::Handle(client, table)
    }

    /// What a decorator or a type says an injected value is.
    pub fn injected(&mut self, of: &TypeName, decorators: &[Node]) -> Value {
        if let Some([entity, ..]) = decorator(decorators, "InjectRepository") {
            let entity = self.eval(entity);
            return self.repository_of(&entity);
        }
        if let Some([model, ..]) = decorator(decorators, "InjectModel") {
            let name = match &model.kind {
                Kind::Member(object, _) => match &object.kind {
                    Kind::Name(name) => name.clone(),
                    _ => return Value::Unknown,
                },
                Kind::Text(name) => name.clone(),
                _ => return Value::Unknown,
            };
            let found = self.lookup(&name);
            let version = Version::None;
            return match found {
                Value::Class(..) | Value::Unknown | Value::Package(..) => {
                    self.model_table(&name, version, Database::Mongo, Library::Mongoose)
                }
                other => other,
            };
        }
        match of.name.as_str() {
            "Repository" => {
                let Some(entity) = &of.argument else {
                    return Value::Unknown;
                };
                let entity = self.lookup(entity);
                self.repository_of(&entity)
            }
            "DataSource" => {
                let database = self.typeorm_database();
                self.client(Library::TypeOrm, database)
            }
            "" => Value::Unknown,
            name => {
                let named = named_table(name);
                match self.lookup(&named.name) {
                    Value::Class(file, class) => self.instance(file, &class),
                    Value::Package(source, path) if &*path == "PrismaClient" && source.contains("prisma") => {
                        self.client(Library::Prisma, self.prisma_database())
                    }
                    _ => Value::Input(name.into()),
                }
            }
        }
    }
}
