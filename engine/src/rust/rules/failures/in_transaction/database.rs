use crate::behaviours::{Answer, for_crate_of};
use crate::rust::crates::Model;
use crate::rust::rules::crates::model_of;
use crate::rust::rules::support::View;
use std::path::Path;

const LIBRARIES: &[&str] = &[
    "sqlx",
    "tokio-postgres",
    "postgres",
    "sea-orm",
    "diesel",
    "diesel-async",
];
const POOLS: &[&str] = &["deadpool-postgres", "bb8-postgres"];
const ONE_DATABASE: &[(&str, Database)] = &[
    ("tokio-postgres", Database::Postgres),
    ("postgres", Database::Postgres),
    ("deadpool-postgres", Database::Postgres),
    ("bb8-postgres", Database::Postgres),
    ("rusqlite", Database::Other),
    ("tokio-rusqlite", Database::Other),
    ("libsql", Database::Other),
    ("mysql", Database::Other),
    ("mysql_async", Database::Other),
    ("tiberius", Database::Other),
];
const POSTGRES_FEATURES: &[&str] = &["postgres", "postgres_backend", "postgres-types", "sqlx-postgres"];
const OTHER_FEATURES: &[&str] = &[
    "any",
    "sqlite",
    "sqlite-unbundled",
    "sqlite-bundled",
    "mysql",
    "mysql_backend",
    "mariadb",
    "mssql",
    "sqlx-sqlite",
    "sqlx-mysql",
    "sqlx-any",
    "returning_clauses_for_sqlite_3_35",
    "sync-connection-wrapper",
];
const POSTGRES_NAMES: &[&str] = &[
    "PgPool",
    "Postgres",
    "PgConnection",
    "PgTransaction",
    "PgPoolOptions",
    "PgConnectOptions",
    "PgListener",
    "PgRow",
    "AsyncPgConnection",
    "PgArguments",
    "PgQueryResult",
    "tokio_postgres",
    "deadpool_postgres",
    "bb8_postgres",
];
const OTHER_STARTS: &[&str] = &["Sqlite", "MySql", "Mysql", "Mssql", "rusqlite", "mysql_async", "libsql"];
const OTHER_NAMES: &[&str] = &["AnyPool", "AnyConnection", "AnyPoolOptions", "MultiConnection"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Database {
    Postgres,
    Other,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Begin,
    Transaction,
    Closure { is_async: bool },
}

fn may_begin(library: &str, form: Form) -> bool {
    match form {
        Form::Begin => matches!(library, "sqlx" | "sea-orm"),
        Form::Transaction => matches!(library, "tokio-postgres" | "postgres"),
        Form::Closure { is_async: true } => matches!(library, "sqlx" | "sea-orm" | "diesel-async"),
        Form::Closure { is_async: false } => library == "diesel",
    }
}

fn is_used(model: &Model, library: &str) -> bool {
    model.dependency(library).is_some()
        || library == "tokio-postgres" && POOLS.iter().any(|pool| model.dependency(pool).is_some())
}

pub fn uses_a_library(view: &View) -> bool {
    let model = model_of(view.file);
    LIBRARIES.iter().any(|library| is_used(&model, library))
}

pub fn has_models(view: &View) -> bool {
    let model = model_of(view.file);
    ["diesel", "diesel-async", "sea-orm"]
        .iter()
        .any(|library| model.dependency(library).is_some())
}

fn is_checked(view: &View, model: &Model, form: Form) -> bool {
    let mut used = LIBRARIES
        .iter()
        .filter(|library| may_begin(library, form) && is_used(model, library))
        .peekable();
    let path = Path::new(&view.file.path);
    used.peek().is_some()
        && used.all(|library| for_crate_of(&format!("{library}/failed-transaction-commits"), path) == Answer::Holds)
}

fn databases(model: &Model) -> Vec<Database> {
    let single = ONE_DATABASE
        .iter()
        .filter(|(library, _)| model.dependency(library).is_some());
    let mut found: Vec<Database> = single.map(|(_, database)| *database).collect();
    for library in ["sqlx", "sea-orm", "diesel", "diesel-async"] {
        let Some(dependency) = model.dependency(library) else {
            continue;
        };
        let features: Vec<&str> = dependency
            .features
            .iter()
            .chain(&dependency.optional_features)
            .map(String::as_str)
            .collect();
        let has = |known: &[&str]| features.iter().any(|feature| known.contains(feature));
        let (postgres, other) = (has(POSTGRES_FEATURES), has(OTHER_FEATURES));
        found.extend(postgres.then_some(Database::Postgres));
        found.extend(other.then_some(Database::Other));
        let wrapper = if library == "diesel" { "diesel-async" } else { "sea-orm" };
        if !postgres && !other && (library == wrapper || model.dependency(wrapper).is_none()) {
            found.push(Database::Unknown);
        }
    }
    found
}

fn names_only_postgres(view: &View) -> bool {
    let named = view
        .all()
        .filter(|node| matches!(view.kind(*node), "identifier" | "type_identifier"));
    let mut has_postgres = false;
    for name in named.map(|node| view.text(node)) {
        if OTHER_NAMES.contains(&name) || OTHER_STARTS.iter().any(|start| name.starts_with(start)) {
            return false;
        }
        has_postgres |= POSTGRES_NAMES.contains(&name);
    }
    has_postgres
}

pub fn is_postgres(view: &View, form: Form) -> bool {
    let model = model_of(view.file);
    is_checked(view, &model, form) && speaks_to_postgres(view, &model)
}

fn speaks_to_postgres(view: &View, model: &Model) -> bool {
    databases(model).iter().all(|database| *database == Database::Postgres) || names_only_postgres(view)
}

pub fn runs_on_postgres(view: &View) -> bool {
    let model = model_of(view.file);
    !databases(&model).is_empty() && speaks_to_postgres(view, &model)
}
