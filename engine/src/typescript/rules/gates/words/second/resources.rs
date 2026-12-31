//! Rules about servers, logs, the process, files and database queries.
use super::super::Words;

pub const WORDS: Words = &[
    (
        "no-listen-on-all-interfaces",
        &[
            &["listen"],
            &["http", "net", "express", "koa", "connect", "polka", "restify"],
        ],
    ),
    ("no-unpaged-listing", &[&["ListObject", "search"]]),
    (
        "no-dropped-log-arguments",
        &[&["trace", "debug", "info", "warn", "error", "fatal"]],
    ),
    (
        "no-interpolated-log-message",
        &[&["trace", "debug", "info", "warn", "error", "fatal"], &["${", "+"]],
    ),
    (
        "no-case-mismatched-lookup",
        &[
            &["LowerCase", "UpperCase"],
            &["includes", "has", "get", "indexOf", "delete"],
        ],
    ),
    (
        "no-lossy-utf8-decode",
        &[
            &["TextDecoder", "readFile"],
            &["writeFile", "appendFile", "JSON", "hash", "==", "!="],
        ],
    ),
    (
        "no-managed-resource-construction-outside-composition-roots",
        &[
            &[
                "Service",
                "Client",
                "Pool",
                "Cache",
                "Store",
                "Scheduler",
                "Transport",
                "Adapter",
                "Server",
                "Worker",
                "Connection",
                "Queue",
                "Producer",
                "Consumer",
                "Broker",
                "Gateway",
                "Database",
                "Emitter",
                "Redis",
                "Stripe",
                "Octokit",
                "OpenAI",
                "Socket",
                "axios",
            ],
            &["new", "create"],
        ],
    ),
    (
        "no-single-shape-manifest-field",
        &[
            &["bundleDependencies", "bundledDependencies", "workspaces", "man"],
            &["manifest", "pkg", "package"],
        ],
    ),
    (
        "no-process-access-outside-composition-root",
        &[&["env", "exit"], &["process", "Deno", "meta", "target"]],
    ),
    (
        "no-process-globals-outside-main-guard",
        &[&["process"], &["argv", "exit"]],
    ),
    (
        "no-unguarded-json-parse",
        &[&["JSON"], &["parse"], &["readFile", "getItem", "text", "message"]],
    ),
    (
        "no-unsafe-path-join",
        &[&["fs", "sendFile"], &["join", "resolve", "normalize", "${", "+"]],
    ),
    (
        "no-eager-relation",
        &[&["eager", "defaultScope"], &["typeorm", "mikro-orm", "sequelize"]],
    ),
    (
        "no-many-to-many-cascade-remove",
        &[
            &["ManyToMany", "many-to-many", "MANY_TO_MANY", "m:n"],
            &["cascade"],
            &["typeorm", "mikro-orm"],
        ],
    ),
    (
        "no-placeholder-implementation",
        &[&[
            "real",
            "actual",
            "simulat",
            "mock",
            "placeholder",
            "dummy",
            "fake",
            "coded",
            "stub",
        ]],
    ),
    // A placeholder list is a `map` and a `join`, in a file that may load no query library.
    (
        "no-unbounded-query-array",
        &[
            &[
                "kysely",
                "knex",
                "typeorm",
                "mikro-orm",
                "drizzle",
                "whereIn",
                "whereNotIn",
                "havingIn",
                "havingNotIn",
                ":...",
                "map",
            ],
            &[
                "kysely",
                "knex",
                "typeorm",
                "mikro-orm",
                "drizzle",
                "whereIn",
                "whereNotIn",
                "havingIn",
                "havingNotIn",
                ":...",
                "join",
            ],
        ],
    ),
    (
        "no-in-memory-query",
        &[
            &["await"],
            &["find", "getMany", "select"],
            &["typeorm", "sequelize", "mikro-orm", "drizzle", "prisma"],
        ],
    ),
];
