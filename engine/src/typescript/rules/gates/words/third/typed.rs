//! Rules that ask the compiler for types.
use super::super::Words;

pub const WORDS: Words = &[
    ("no-chunkwise-stream-text", &[&["'data'", "\"data\"", "await"]]),
    (
        "no-multiple-collection-joins",
        &[
            &["relations", "populate", "include", "createQueryBuilder"],
            &["find", "createQueryBuilder"],
        ],
    ),
    (
        "no-accumulator-concat",
        &[&["reduce", "concat", "new"], &["reduce", "concat", "map", "set"]],
    ),
    ("no-falsy-default", &[&["||", "?"]]),
    (
        "no-unguarded-deleted-items",
        &[&["for", "map", "filter", "some", "every", "find"]],
    ),
    ("no-empty-every-signal", &[&["every"]]),
    (
        "no-unversioned-orm-entity",
        &[&["find"], &["save", "persistAndFlush", "update", "flush"]],
    ),
    ("no-forwarding-method-alias", &[&["class"], &["this"]]),
    ("no-unmapped-exception", &[&["Controller", "Resolver"]]),
    ("no-remote-call-in-transaction", &[&["transaction", "begin"]]),
    (
        "no-remote-call-under-lock",
        &[&["runExclusive", "acquire", "request", "using"]],
    ),
    (
        "no-io-in-loop",
        &[&[
            "for", "while", "map", "filter", "reduce", "some", "every", "find", "sort", "Array",
        ]],
    ),
    (
        "no-unisolated-job-loop",
        &[&["@nestjs/schedule", "bull", "agenda", "node-cron"]],
    ),
    ("no-lossy-json-stringify", &[&["stringify"]]),
    ("no-lazy-relation-in-loop", &[&["find", "getMany"]]),
    ("no-ambiguous-lookup-key", &[&["${", "join", "+"]]),
    (
        "no-lookup-per-element",
        &[
            &["rxjs"],
            &["mergeMap", "flatMap", "concatMap", "switchMap", "exhaustMap"],
        ],
    ),
    (
        "no-blank-number-coercion",
        &[
            &["Number", "+"],
            &["isNaN", "isFinite", "isInteger", "isSafeInteger", "===", "!=="],
        ],
    ),
    (
        "no-optional-orm-filter",
        &[
            &["where", "findOneBy", "findBy", "findAndCountBy", "countBy"],
            &["find", "count", "aggregate", "groupBy", "updateMany", "deleteMany"],
        ],
    ),
    ("no-string-as-regex", &[&["RegExp", "match", "search"]]),
    ("no-expanding-replacement-string", &[&["replace"]]),
    (
        "no-lookup-as-presence",
        &[&["get", "===", "!=="], &["set", "undefined", "null"]],
    ),
    ("no-unhandled-void-promise", &[&["void"]]),
    ("no-unscoped-record-access", &[&["find", "update", "delete"], &["id"]]),
    (
        "no-query-per-parent",
        &[
            &["ResolveField", "FieldResolver", "ResolveProperty", "olver"],
            &["graphql", "@apollo/", "apollo-server", "mercurius"],
        ],
    ),
    (
        "no-loaded-rows-saved-back",
        &[
            &["await"],
            &["find", "getMany", "select"],
            &["flush", "save", "bulkCreate", "remove", "delete", "destroy", "update"],
        ],
    ),
    (
        "no-whole-rows-for-one-value",
        &[&["await"], &["find", "getMany", "select", "count"]],
    ),
    (
        "no-array-spread-arguments",
        &[
            &["..."],
            &["push", "unshift", "splice", "Math", "fromCharCode", "fromCodePoint"],
        ],
    ),
    ("no-shadowed-spread-key", &[&["..."]]),
    (
        "no-stale-retry-after-conflict",
        &[&["OptimisticLockVersionMismatchError"], &["save"]],
    ),
    ("shorter-boolean-logic", &[&["&&", "||"]]),
    (
        "no-unguarded-cyclic-recursion",
        &[&[
            "cause",
            "parents",
            "references",
            "dependenc",
            "dependents",
            "deps",
            "importers",
            "imports",
            "edges",
            "links",
            "neighbors",
            "supertype",
            "base",
            "types",
            "target",
            "constraint",
            "resolvedTypeArguments",
            "getTypeArguments",
        ]],
    ),
    ("no-early-wait-on-started-work", &[&["await"]]),
    (
        "exhaustive-union-predicate",
        &[
            &["||", "&&", "includes", "has", "switch"],
            &["===", "!==", "includes", "has", "case"],
        ],
    ),
    ("no-union-order-dependence", &[&["types", "typeToString"]]),
    (
        "no-retry-without-idempotency",
        &[&["catch", "retry", "exponential-backoff", "execute"]],
    ),
];
