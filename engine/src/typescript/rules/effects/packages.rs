//! Which libraries do input and output: database drivers and ORMs, HTTP and cloud clients, message brokers,
//! and Node.js's own network modules. `library_kind` says what a call of a package's API does.
use super::views::{Argument, CallView};
use crate::typescript::rules::contracts::prisma::is_generated_prisma_client;
use crate::typescript::rules::typed::types::Types;
use std::io::{BufRead, BufReader};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IoKind {
    Database,
    Remote,
    Message,
}

impl IoKind {
    pub fn tag(self) -> &'static str {
        match self {
            IoKind::Database => "database",
            IoKind::Remote => "remote",
            IoKind::Message => "message",
        }
    }
}

const DATABASE_PACKAGES: [&str; 34] = [
    "pg",
    "pg-pool",
    "pg-promise",
    "postgres",
    "mysql",
    "mysql2",
    "mysql2/promise",
    "mariadb",
    "mongodb",
    "mongoose",
    "redis",
    "@redis/client",
    "ioredis",
    "typeorm",
    "sequelize",
    "sequelize-typescript",
    "knex",
    "kysely",
    "objection",
    "drizzle-orm",
    "@prisma/client",
    ".prisma/client",
    "@aws-sdk/client-dynamodb",
    "@aws-sdk/lib-dynamodb",
    "@neondatabase/serverless",
    "@planetscale/database",
    "@libsql/client",
    "cassandra-driver",
    "@google-cloud/firestore",
    "@google-cloud/datastore",
    "@google-cloud/spanner",
    "@elastic/elasticsearch",
    "@supabase/supabase-js",
    "@supabase/postgrest-js",
];
const DATABASE_SCOPES: [&str; 2] = ["@mikro-orm/", "drizzle-orm/"];
const BUILDER_PACKAGES: [&str; 7] = [
    "knex",
    "mongoose",
    "kysely",
    "objection",
    "drizzle-orm",
    "@supabase/supabase-js",
    "@supabase/postgrest-js",
];
const CACHE_PACKAGES: [&str; 6] = [
    "redis",
    "@redis/client",
    "ioredis",
    "cache-manager",
    "keyv",
    "node-cache",
];
const SYNC_DATABASE_PACKAGES: [&str; 3] = ["better-sqlite3", "sqlite3", "node:sqlite"];
const SYNC_DATABASE_CALLS: [&str; 7] = ["get", "all", "run", "iterate", "exec", "pragma", "each"];
const REMOTE_PACKAGES: [&str; 19] = [
    "axios",
    "got",
    "undici",
    "undici-types",
    "node-fetch",
    "cross-fetch",
    "ky",
    "superagent",
    "needle",
    "@grpc/grpc-js",
    "stripe",
    "googleapis",
    "graphql-request",
    "octokit",
    "@octokit/core",
    "@octokit/graphql",
    "@octokit/plugin-rest-endpoint-methods",
    "@octokit/request",
    "@octokit/rest",
];
const REMOTE_SCOPES: [&str; 3] = ["@aws-sdk/", "@google-cloud/", "@azure/"];
const OCTOKIT_SETUP: &[&str] = &["auth", "getInstallationOctokit"];
/// Calls that give a promise but only set a client up.
const SETUP_CALLS: [(&str, &[&str]); 4] = [
    (
        "@supabase/supabase-js",
        &[
            "removeChannel",
            "removeAllChannels",
            "getSession",
            "startAutoRefresh",
            "stopAutoRefresh",
        ],
    ),
    ("octokit", OCTOKIT_SETUP),
    ("@octokit/core", OCTOKIT_SETUP),
    ("@octokit/rest", OCTOKIT_SETUP),
];
const REQUESTS: &[&str] = &["request", "get"];
const BUILT_IN_CALLS: [(&str, &[&str]); 7] = [
    ("http", REQUESTS),
    ("https", REQUESTS),
    ("http2", &["connect", "request"]),
    ("net", &["connect", "createConnection"]),
    ("tls", &["connect"]),
    ("dns", &["lookup", "lookupService", "reverse"]),
    ("dns/promises", &["lookup", "lookupService", "reverse"]),
];
const PUBLISH: &[&str] = &["publish", "publishMessage", "publishJSON"];
const AMQP_PUBLISH: &[&str] = &["publish", "sendToQueue"];
pub const MESSAGE_PACKAGES: [(&str, &[&str]); 9] = [
    ("kafkajs", &["send", "sendBatch"]),
    ("amqplib", AMQP_PUBLISH),
    ("amqp-connection-manager", AMQP_PUBLISH),
    ("@google-cloud/pubsub", PUBLISH),
    ("nats", &["publish"]),
    ("bullmq", &["add", "addBulk"]),
    ("bull", &["add", "addBulk"]),
    ("bee-queue", &["createJob"]),
    ("@azure/service-bus", &["sendMessages", "scheduleMessages"]),
];
/// Broker clients that also make plain remote calls: (package, publishing commands, publishing methods).
pub const BROKER_CLIENTS: [(&str, &[&str], &[&str]); 2] = [
    (
        "@aws-sdk/client-sqs",
        &["SendMessageCommand", "SendMessageBatchCommand"],
        &["sendMessage", "sendMessageBatch"],
    ),
    (
        "@aws-sdk/client-sns",
        &["PublishCommand", "PublishBatchCommand"],
        &["publish", "publishBatch"],
    ),
];
const DRIZZLE_OPERATORS: [&str; 30] = [
    "eq",
    "ne",
    "gt",
    "gte",
    "lt",
    "lte",
    "and",
    "or",
    "not",
    "isNull",
    "isNotNull",
    "inArray",
    "notInArray",
    "like",
    "ilike",
    "notLike",
    "notIlike",
    "between",
    "notBetween",
    "exists",
    "notExists",
    "asc",
    "desc",
    "sql",
    "placeholder",
    "arrayContains",
    "arrayContained",
    "arrayOverlaps",
    "getTableName",
    "getTableColumns",
];
const SQL_FRAGMENTS: [&str; 5] = ["raw", "join", "identifier", "placeholder", "empty"];
const PRISMA_FRAGMENTS: [&str; 4] = ["sql", "raw", "join", "empty"];
const GENERATED_PRISMA: &str = ".prisma/client";
/// The lines the `prisma-client` and the `prisma-client-js` generator write at the top of a client;
/// the last is that of Prisma 4.11 to 4.14 and of the first `prisma-client`.
const PRISMA_MARKS: [&str; 3] = [
    "/* !!! This is code generated by Prisma. Do not edit directly.",
    "export type PrismaPromise<T> = $Public.PrismaPromise<T>",
    "export type PrismaPromise<T> = runtime.Types.Public.PrismaPromise<T>",
];
const MARKED_LINES: usize = 20;

fn module_name(specifier: &str) -> &str {
    let bare = specifier.strip_prefix("node:").unwrap_or(specifier);
    if BUILT_IN_CALLS.iter().any(|(name, _)| *name == bare) {
        bare
    } else {
        specifier
    }
}

/// `packageFromPath`: the package a file of `node_modules` belongs to, `@types/` left out.
pub fn package_from_path(file: &str) -> Option<String> {
    let normalized = file.replace('\\', "/");
    let index = normalized.rfind("/node_modules/")?;
    let parts: Vec<&str> = normalized[index + "/node_modules/".len()..].split('/').collect();
    let first = parts.first().copied().unwrap_or_default();
    let count = if first.starts_with('@') || first == ".prisma" {
        2
    } else {
        1
    };
    let joined = parts.iter().take(count).copied().collect::<Vec<_>>().join("/");
    Some(joined.strip_prefix("@types/").map(str::to_string).unwrap_or(joined))
}

fn has_prisma_mark(file: &str) -> bool {
    let Ok(opened) = std::fs::File::open(file) else {
        return false;
    };
    let mut lines = BufReader::new(opened).lines().take(MARKED_LINES).map_while(Result::ok);
    lines.any(|line| PRISMA_MARKS.iter().any(|mark| line.starts_with(mark)))
}

impl Types {
    /// `declaringPackage`: the package a file belongs to, `.prisma/client` for a Prisma client generated into the
    /// project's own source.
    pub fn declaring_package(&mut self, file: &str) -> Option<String> {
        package_from_path(file).or_else(|| self.is_generated_prisma(file).then(|| GENERATED_PRISMA.to_string()))
    }

    fn is_generated_prisma(&mut self, file: &str) -> bool {
        let key = format!("generated-prisma:{file}");
        if let Some(known) = self.kept.get(&key) {
            return *known;
        }
        let found = has_prisma_mark(file) || is_generated_prisma_client(file);
        self.kept.insert(key, found);
        found
    }
}

pub fn is_database_package(name: &str) -> bool {
    DATABASE_PACKAGES.contains(&name) || DATABASE_SCOPES.iter().any(|scope| name.starts_with(scope))
}

fn is_remote_package(name: &str) -> bool {
    REMOTE_PACKAGES.contains(&name) || REMOTE_SCOPES.iter().any(|scope| name.starts_with(scope))
}

pub fn is_cache_package(name: &str) -> bool {
    CACHE_PACKAGES.contains(&name)
}

pub fn is_builder_package(name: &str) -> bool {
    BUILDER_PACKAGES.contains(&name) || name.starts_with("drizzle-orm/")
}

fn has_method(methods: &[&str], view: &CallView<impl Sized>) -> bool {
    view.method.as_deref().is_some_and(|method| methods.contains(&method))
}

fn is_expression_helper(package: &str, view: &CallView<impl Sized>) -> bool {
    let Some(first) = view.names.first().map(String::as_str) else {
        return false;
    };
    let second = view.names.get(1).map(String::as_str);
    let rest = view.names.len() > 2;
    if package == "drizzle-orm" || package.starts_with("drizzle-orm/") {
        let fragment = second.is_some_and(|second| first == "sql" && SQL_FRAGMENTS.contains(&second));
        return !rest && second.map_or(DRIZZLE_OPERATORS.contains(&first), |_| fragment);
    }
    let prisma = package == "@prisma/client" || package == ".prisma/client" || package.starts_with("@prisma/client/");
    prisma && first == "Prisma" && !rest && second.is_some_and(|second| PRISMA_FRAGMENTS.contains(&second))
}

/// `isKnownPackage`: a package whose calls are told apart by what the package does, not by their names.
pub fn is_known_package(specifier: &str) -> bool {
    let name = module_name(specifier);
    BUILT_IN_CALLS.iter().any(|(built_in, _)| *built_in == name)
        || message_packages().any(|package| package == name)
        || is_database_package(name)
        || is_remote_package(name)
}

/// `messagePackages`.
pub fn message_packages() -> impl Iterator<Item = &'static str> {
    MESSAGE_PACKAGES
        .iter()
        .map(|(name, _)| *name)
        .chain(BROKER_CLIENTS.iter().map(|(name, _, _)| *name))
}

/// `isClientSetup`: a call that sets a client up, reads what it holds, or writes to its log.
fn is_client_setup(package: &str, view: &CallView<impl Sized>) -> bool {
    let setup = SETUP_CALLS.iter().find(|(name, _)| *name == package);
    setup.is_some_and(|(_, methods)| {
        has_method(methods, view) || (*methods == OCTOKIT_SETUP && view.owner() == Some("log"))
    })
}

/// `libraryKind`; `is_async(builder)` says whether the call's result is awaited (for query builders, only when
/// the chain ends in an executing method or the result is consumed).
pub fn library_kind<R>(specifier: &str, view: &CallView<R>, is_async: &mut dyn FnMut(bool) -> bool) -> Option<IoKind> {
    let name = module_name(specifier);
    if is_client_setup(name, view) || is_expression_helper(name, view) {
        return None;
    }
    if let Some((_, calls)) = BUILT_IN_CALLS.iter().find(|(built_in, _)| *built_in == name) {
        let resolves = name.starts_with("dns")
            && view
                .method
                .as_deref()
                .is_some_and(|method| method.starts_with("resolve"));
        return (has_method(calls, view) || resolves).then_some(IoKind::Remote);
    }
    if let Some((_, methods)) = MESSAGE_PACKAGES.iter().find(|(package, _)| *package == name) {
        return has_method(methods, view).then_some(IoKind::Message);
    }
    if let Some((_, commands, methods)) = BROKER_CLIENTS.iter().find(|(package, _, _)| *package == name) {
        let command = match view.args.first() {
            Some(Argument::New { name, .. }) => Some(name.as_str()),
            _ => None,
        };
        let publishes = command.is_some_and(|command| commands.contains(&command)) || has_method(methods, view);
        let kind = if publishes { IoKind::Message } else { IoKind::Remote };
        return is_async(false).then_some(kind);
    }
    if SYNC_DATABASE_PACKAGES.contains(&name) {
        return if has_method(&SYNC_DATABASE_CALLS, view) {
            Some(IoKind::Database)
        } else {
            is_async(false).then_some(IoKind::Database)
        };
    }
    if is_database_package(name) {
        return is_async(is_builder_package(name)).then_some(IoKind::Database);
    }
    (is_remote_package(name) && is_async(false)).then_some(IoKind::Remote)
}

/// The publishing contract of a broker package: the key that deduplicates a message and the argument it is in.
pub fn deduplication_key(package: &str) -> Option<(&'static str, usize)> {
    match package {
        "@aws-sdk/client-sqs" | "@aws-sdk/client-sns" => Some(("MessageDeduplicationId", 2)),
        "bullmq" | "bull" => Some(("jobId", 2)),
        "nats" => Some(("msgID", 2)),
        "@azure/service-bus" => Some(("messageId", 0)),
        _ => None,
    }
}
