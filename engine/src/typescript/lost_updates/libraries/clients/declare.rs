//! How clients, tables and models come to be.
use super::transactions::level_of;
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::project::databases::{Database, provider};
use crate::typescript::lost_updates::value::{Client, Library, Table, Value, Version};
use std::rc::Rc;

pub fn database_of_import(source: &str) -> Database {
    let source = source
        .strip_prefix("@mikro-orm/")
        .map_or(source, |driver| match driver {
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

fn mongoose_version(schema: Option<&Value>) -> Version {
    let options = schema.and_then(|schema| schema.get("$options"));
    match options.and_then(|options| options.get("optimisticConcurrency")) {
        Some(Value::Bool(true)) => Version::MongooseCompared,
        Some(Value::Bool(false)) | None => Version::None,
        Some(_) => Version::MongooseList,
    }
}

impl Machine<'_> {
    pub(super) fn model_table(&mut self, name: &str, version: Version, database: Database, library: Library) -> Value {
        let table = Rc::new(Table {
            name: name.to_string(),
            version,
            ..Table::default()
        });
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
                let version = self.versioned_by_setting(mongoose_version(Some(&second)));
                self.model_table(&name, version, Database::Mongo, Library::Mongoose)
            }
            ("mongoose", "startSession") => self.client(Library::Mongoose, Database::Mongo),
            ("mongoose", "transaction") => match self.client(Library::Mongoose, Database::Mongo) {
                Value::Client(session) => {
                    let tx = self.begin(Default::default());
                    self.open.insert(session.id, tx);
                    self.within(tx, &first, vec![Value::Client(session)])
                }
                _ => Value::Unknown,
            },
            (
                "@supabase/supabase-js" | "@supabase/ssr",
                "createClient" | "createServerClient" | "createBrowserClient",
            ) => self.client(Library::Supabase, Database::Postgres),
            ("knex", _) => {
                let driver = first
                    .get("client")
                    .and_then(Value::text)
                    .map_or(Database::Unknown, provider);
                self.client(Library::Knex, driver)
            }
            ("postgres", "default") | ("postgres", "*") => self.client(Library::Sql, Database::Postgres),
            ("mysql2/promise" | "mysql2" | "mysql", "createPool" | "createConnection") => {
                let found = self.client(Library::Sql, Database::MySqlDriver);
                match (found, last) {
                    (Value::Client(client), "createPool") => Value::Client(Rc::new(Client {
                        pooled: true,
                        ..(*client).clone()
                    })),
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

    /// `schema.set(…)` and `mongoose.set(…)` can switch the comparison on away from where the schema is declared.
    fn versioned_by_setting(&self, version: Version) -> Version {
        match version {
            Version::None if self.project.settings.compares_versions => Version::MongooseCompared,
            other => other,
        }
    }

    fn sequelize(&mut self, options: Option<&Value>) -> Value {
        let dialect = options.and_then(|options| options.get("dialect")).and_then(Value::text);
        let database = dialect.map_or(Database::Unknown, provider);
        let defined = options
            .and_then(|options| options.get("define"))
            .and_then(|define| define.get("version"));
        match self.client(Library::Sequelize, database) {
            Value::Client(client) => {
                let versioned = defined.is_some_and(Value::is_true);
                Value::Client(Rc::new(Client {
                    versioned,
                    ..(*client).clone()
                }))
            }
            other => other,
        }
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
                let database = adapter.unwrap_or(self.prisma_database());
                let level = first
                    .get("transactionOptions")
                    .and_then(|options| options.get("isolationLevel"))
                    .map(level_of);
                match self.client(Library::Prisma, database) {
                    Value::Client(client) => Value::Client(Rc::new(Client {
                        level: level.unwrap_or_default(),
                        ..(*client).clone()
                    })),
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
            ("sequelize", "Sequelize" | "default") => self.sequelize(
                values
                    .iter()
                    .rev()
                    .find(|v| v.get("dialect").or_else(|| v.get("define")).is_some()),
            ),
            ("typeorm", "DataSource") => {
                let kind = first
                    .get("type")
                    .and_then(Value::text)
                    .map_or(Database::Unknown, provider);
                let level = first.get("isolationLevel").map(level_of).unwrap_or_default();
                match self.client(Library::TypeOrm, kind) {
                    Value::Client(client) => Value::Client(Rc::new(Client {
                        level,
                        ..(*client).clone()
                    })),
                    other => other,
                }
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
}
