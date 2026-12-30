//! Whether a module talks to a database, as the packages it imports say.
use crate::typescript::structure::reuse::modules::Import;
use serde::Serialize;

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Persistence {
    /// It defines what is stored: a table, an entity or a schema.
    Entity,
    DataAccess,
}

/// The names that make a module an entity, by the module they come from.
const ENTITY_NAMES: &[(&str, &[&str])] = &[
    ("typeorm", &["Entity"]),
    ("@mikro-orm/core", &["Entity"]),
    ("sequelize-typescript", &["Table"]),
    ("sequelize", &["Model"]),
    ("mongoose", &["Schema", "model"]),
    ("drizzle-orm/pg-core", &["pgTable", "pgSchema"]),
    ("drizzle-orm/mysql-core", &["mysqlTable"]),
    ("drizzle-orm/sqlite-core", &["sqliteTable"]),
];

const READ_MODEL_NAMES: &[(&str, &[&str])] = &[("typeorm", &["ViewEntity"])];

const DATA_ACCESS_NAMES: &[&str] = &[
    "DataSource",
    "EntityManager",
    "Repository",
    "EntityRepository",
    "MikroORM",
    "Sequelize",
    "getRepository",
    "getConnection",
    "createConnection",
    "QueryRunner",
];

struct Taken<'i> {
    specifier: &'i str,
    /// A default, namespace or dynamic import: it may use anything of the package.
    whole: bool,
    names: Vec<&'i str>,
}

fn is_database_package(specifier: &str) -> bool {
    let mut parts = specifier.split('/');
    let (first, second) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    match first {
        "pg"
        | "pg-promise"
        | "postgres"
        | "mysql"
        | "mysql2"
        | "mongodb"
        | "mongoose"
        | "redis"
        | "ioredis"
        | "sqlite3"
        | "better-sqlite3"
        | "knex"
        | "kysely"
        | "objection"
        | "sequelize"
        | "sequelize-typescript"
        | "typeorm"
        | "drizzle-orm"
        | "cassandra-driver" => true,
        "@mikro-orm" => !second.is_empty(),
        "@nestjs" => second == "typeorm",
        "@prisma" | "@libsql" => second == "client",
        "@planetscale" => second == "database",
        "@neondatabase" => second == "serverless",
        "@vercel" => second == "postgres",
        "@elastic" => second == "elasticsearch",
        "@aws-sdk" => matches!(second, "client-dynamodb" | "lib-dynamodb"),
        "@google-cloud" => second == "firestore",
        _ => false,
    }
}

/// Whether the names of a package say how classes map to tables, so that only some of them read or write data.
fn is_mapping_package(specifier: &str) -> bool {
    let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
    let dialect = specifier
        .strip_prefix("drizzle-orm/")
        .and_then(|rest| rest.strip_suffix("-core"));
    matches!(specifier, "typeorm" | "@mikro-orm/core" | "sequelize-typescript")
        || dialect.is_some_and(|dialect| !dialect.is_empty() && dialect.chars().all(is_word))
}

/// Whether a name of a database package is only a value or a type, which reads no data.
fn is_value(specifier: &str, name: &str) -> bool {
    match specifier {
        "@prisma/client" => name != "PrismaClient",
        "mongoose" => matches!(
            name,
            "Types" | "SchemaTypes" | "isValidObjectId" | "isObjectIdOrHexString"
        ),
        _ => false,
    }
}

fn accesses_data(taken: &Taken) -> bool {
    if taken.whole {
        return true;
    }
    if is_mapping_package(taken.specifier) {
        return taken.names.iter().any(|name| DATA_ACCESS_NAMES.contains(name));
    }
    let has_values = matches!(taken.specifier, "@prisma/client" | "mongoose");
    !has_values || !taken.names.iter().all(|name| is_value(taken.specifier, name))
}

fn takes_any(taken: &[Taken], wanted: &[(&str, &[&str])]) -> bool {
    taken.iter().any(|import| {
        let names = wanted.iter().filter(|(specifier, _)| *specifier == import.specifier);
        names
            .flat_map(|(_, names)| *names)
            .any(|name| import.names.contains(name))
    })
}

pub fn persistence(imports: &[Import], dynamic: &[String]) -> Option<Persistence> {
    let written = imports.iter().filter(|import| !import.type_only).map(|import| Taken {
        specifier: &import.specifier,
        whole: import.default_name.is_some() || import.namespace_name.is_some(),
        names: (import.named.iter())
            .filter(|name| !name.type_only)
            .map(|name| name.imported.as_str())
            .collect(),
    });
    let loaded = dynamic.iter().map(|specifier| Taken {
        specifier,
        whole: true,
        names: Vec::new(),
    });
    let taken: Vec<Taken> = written
        .chain(loaded)
        .filter(|import| is_database_package(import.specifier))
        .collect();
    if takes_any(&taken, ENTITY_NAMES) {
        return Some(Persistence::Entity);
    }
    let reads = !takes_any(&taken, READ_MODEL_NAMES) && taken.iter().any(accesses_data);
    reads.then_some(Persistence::DataAccess)
}
