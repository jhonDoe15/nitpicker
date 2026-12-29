//! How clients, tables and models come to be.
use super::transactions::level_of;
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::ir::{Class, Kind, Node, Stmt, TypeName};
use crate::typescript::lost_updates::project::databases::{Database, provider};
use crate::typescript::lost_updates::value::{Client, Library, Table, Value, Version};
use std::rc::Rc;
use std::sync::Arc;

pub fn database_of_import(source: &str) -> Database {
    let source = source.strip_prefix("@mikro-orm/").map_or(source, |driver| match driver {
        "postgresql" => "pg",
        "mysql" => "mysql2",
        other => other,
    });
    let driver = source.strip_prefix("drizzle-orm/").unwrap_or(source);
    match driver {
        "pg" | "node-postgres" | "postgres" | "postgres-js" | "vercel-postgres" | "@vercel/postgres" => {
            Database::Postgres
        }
        "@neondatabase/serverless" | "neon-http" | "neon-serverless" | "pg-proxy" => Database::Postgres,
        "mysql2" | "mysql2/promise" | "mysql" | "planetscale-serverless" => Database::MySqlDriver,
        "better-sqlite3" | "bun-sqlite" | "bun:sqlite" | "expo-sqlite" | "op-sqlite" | "expo" => Database::Local,
        "libsql" | "d1" | "sqlite" => Database::Sqlite,
        "mariadb" => Database::MariaDb,
        _ => Database::Unknown,
    }
}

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

fn mongoose_version(schema: Option<&Value>) -> Version {
    let options = schema.and_then(|schema| schema.get("$options"));
    match options.and_then(|options| options.get("optimisticConcurrency")) {
        Some(Value::Bool(true)) => Version::MongooseCompared,
        Some(Value::Bool(false)) | None => Version::None,
        Some(_) => Version::MongooseList,
    }
}

impl Machine<'_> {
    fn model_table(&mut self, name: &str, version: Version, database: Database, library: Library) -> Value {
        let table = Rc::new(Table { name: name.to_string(), version, ..Table::default() });
        match self.client(library, database) {
            Value::Client(client) => Value::Handle(client, table),
            _ => Value::Unknown,
        }
    }

    pub fn package_call(&mut self, source: &str, path: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned().unwrap_or_default();
        let last = path.rsplit('.').next().unwrap_or(path);
        if source.starts_with("drizzle-orm") {
            return self.drizzle_function(source, path, values);
        }
        match (source, last) {
            ("mongoose", "model") => {
                let name = first.text().unwrap_or_default().to_string();
                let version = mongoose_version(Some(&second));
                self.model_table(&name, version, Database::Mongo, Library::Mongoose)
            }
            ("mongoose", "startSession") => self.client(Library::Mongoose, Database::Mongo),
            ("mongoose", "transaction") => {
                let tx = self.begin(Default::default());
                self.within(tx, &first, Vec::new())
            }
            (
                "@supabase/supabase-js" | "@supabase/ssr",
                "createClient" | "createServerClient" | "createBrowserClient",
            ) => self.client(Library::Supabase, Database::Postgres),
            ("knex", _) => {
                let driver = first.get("client").and_then(Value::text).map_or(Database::Unknown, provider);
                self.client(Library::Knex, driver)
            }
            ("postgres", "default") | ("postgres", "*") => self.client(Library::Sql, Database::Postgres),
            ("mysql2/promise" | "mysql2" | "mysql", "createPool" | "createConnection") => {
                let found = self.client(Library::Sql, Database::MySqlDriver);
                match (found, last) {
                    (Value::Client(client), "createPool") => {
                        Value::Client(Rc::new(Client { pooled: true, ..(*client).clone() }))
                    }
                    (found, _) => found,
                }
            }
            (source, "getFirestore" | "firestore") if source.contains("firebase") => {
                self.client(Library::Firestore, Database::Firestore)
            }
            (source, "doc" | "collection" | "getDoc" | "updateDoc" | "setDoc" | "runTransaction" | "increment")
                if source.contains("firestore") =>
            {
                self.firestore_function(last, values)
            }
            ("@mikro-orm/core" | "@mikro-orm/postgresql" | "@mikro-orm/mysql", "init") => {
                let database = database_of_import(source);
                let em = self.client(Library::Mikro, database);
                Value::object(vec![("em", em)])
            }
            _ if path.starts_with("MikroORM.") => {
                let em = self.client(Library::Mikro, database_of_import(source));
                Value::object(vec![("em", em)])
            }
            _ => self.unseen(last, values),
        }
    }

    fn sequelize(&mut self, options: Option<&Value>) -> Value {
        let dialect = options.and_then(|options| options.get("dialect")).and_then(Value::text);
        let database = dialect.map_or(Database::Unknown, provider);
        self.client(Library::Sequelize, database)
    }

    /// `new X(…)` for something from a package.
    pub fn new_of(&mut self, source: &str, path: &str, values: &[Value]) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let last = path.rsplit('.').next().unwrap_or(path);
        let option = |key: &str| values.iter().find_map(|value| value.get(key).cloned());
        match (source, last) {
            (_, "PrismaClient") => {
                let adapter = option("adapter").and_then(|adapter| match adapter {
                    Value::Text(database) => Some(provider(&database)),
                    _ => None,
                });
                let database = adapter.unwrap_or(self.project.settings.prisma);
                let level =
                    first.get("transactionOptions").and_then(|options| options.get("isolationLevel")).map(level_of);
                match self.client(Library::Prisma, database) {
                    Value::Client(client) => {
                        Value::Client(Rc::new(Client { level: level.unwrap_or_default(), ..(*client).clone() }))
                    }
                    other => other,
                }
            }
            ("@prisma/adapter-pg", _) => Value::Text("postgresql".into()),
            (_, "Decimal") => first,
            ("pg" | "@neondatabase/serverless" | "@vercel/postgres", "Pool" | "Client" | "default.Pool") => {
                let serializable = first
                    .get("options")
                    .and_then(Value::text)
                    .is_some_and(|options| options.contains("default_transaction_isolation=serializable"));
                match self.client(Library::Sql, Database::Postgres) {
                    Value::Client(client) => Value::Client(Rc::new(Client {
                        pooled: last.ends_with("Pool"),
                        level: if serializable {
                            crate::typescript::lost_updates::value::Level::Serializable
                        } else {
                            client.level
                        },
                        ..(*client).clone()
                    })),
                    other => other,
                }
            }
            ("sequelize", "Sequelize" | "default") => {
                self.sequelize(values.iter().rev().find(|v| v.get("dialect").is_some()))
            }
            ("typeorm", "DataSource") => {
                let kind = first.get("type").and_then(Value::text).map_or(Database::Unknown, provider);
                self.client(Library::TypeOrm, kind)
            }
            ("mongodb", "MongoClient") => self.client(Library::Mongo, Database::Mongo),
            ("mongoose", "Schema") => {
                let second = values.get(1).cloned().unwrap_or_default();
                Value::object(vec![("$schema", first), ("$options", second)])
            }
            ("kysely", "Kysely") => {
                let dialect = match first.get("dialect") {
                    Some(Value::Text(name)) => provider(name),
                    _ => Database::Unknown,
                };
                self.client(Library::Kysely, dialect)
            }
            ("kysely", "PostgresDialect") => Value::Text("postgresql".into()),
            ("kysely", "MysqlDialect") => Value::Text("mysql2".into()),
            ("kysely", "SqliteDialect") => Value::Text("sqlite".into()),
            _ => Value::Unknown,
        }
    }

    /// The model that `class X extends Model` and `X.init(…)` declare.
    pub fn model_class(&mut self, file: usize, class: &Class) -> Option<Value> {
        let project = self.project;
        let options = project.modules[file].body.iter().find_map(|statement| {
            let Stmt::Expr(node) = statement else { return None };
            let Kind::Call(callee, arguments) = &node.kind else { return None };
            let Kind::Member(object, method) = &callee.kind else { return None };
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
            _ => Version::None,
        };
        let table = Rc::new(Table { name: class.name.clone(), version, ..Table::default() });
        Some(Value::Handle(client.clone(), table))
    }

    pub fn defined_model(&mut self, client: Rc<Client>, values: &[Value]) -> Value {
        let name = values.first().and_then(Value::text).unwrap_or_default();
        let versioned = values.get(2).and_then(|options| options.get("version")).is_some_and(Value::is_true);
        let table = Rc::new(Table {
            name: name.to_string(),
            version: if versioned { Version::Sequelize } else { Version::None },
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
                        self.client(Library::Prisma, self.project.settings.prisma)
                    }
                    _ => Value::Input(name.into()),
                }
            }
        }
    }
}
