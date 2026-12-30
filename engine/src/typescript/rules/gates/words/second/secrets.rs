//! Rules about query order, recursion, request input, secrets and commands.
use super::super::Words;

pub const WORDS: Words = &[
    (
        "no-unordered-query",
        &[&[
            "limit",
            "offset",
            "take",
            "skip",
            "cursor",
            "fetch",
            "_agg",
            "jsonAgg",
            "jsonArrayFrom",
        ]],
    ),
    ("no-cache-after-guard-fallback", &[&["set"], &["add", "has"], &["if"]]),
    (
        "no-unguarded-recursion-entry",
        &[&["Set", "Map"], &["add", "has", "set", "get", "delete"]],
    ),
    (
        "no-operand-depth-recursion",
        &[
            &["left", "lhs"],
            &["right", "rhs"],
            &["operator", "binary", "infix", "operand"],
        ],
    ),
    (
        "no-slash-only-redirect-guard",
        &[&["\"/\"", "'/'", "`/`", "\"\\/\"", "'\\/'", "`\\/`", "^\\/", "pathname"]],
    ),
    ("no-accumulating-group-spread", &[&["..."], &["??", "||"]]),
    (
        "no-loop-invariant-copy",
        &[&["...", "structuredClone", "Array", "Buffer", "slice", "Map", "Set"]],
    ),
    (
        "no-uncoerced-request-input",
        &[
            &["parse", "spa", "@hono/", "@t3-oss/", "schema", "@nestjs/"],
            &["query", "param", "header", "form", "body", "env"],
        ],
    ),
    ("no-unchecked-response-json", &[&["fetch"], &["json"]]),
    // The words that name a secret, then the shapes of a credential: `ghp_...`, `sk-...`, `https://user:password@host`.
    (
        "no-hardcoded-secret",
        &[&[
            "pass",
            "pwd",
            "secret",
            "token",
            "credential",
            "key",
            "AKIA",
            "ghp_",
            "gho_",
            "ghu_",
            "ghs_",
            "ghr_",
            "xox",
            "k_live_",
            "k_test_",
            "sk-",
            "django-insecure",
            "bearer",
            "basic",
            "://",
            ":\\/\\/",
            ":/\\/",
            ":\\//",
        ]],
    ),
    (
        "no-secret-in-log",
        &[
            &["pass", "pwd", "secret", "token", "credential", "key"],
            &[
                "log",
                "console",
                "winston",
                "pino",
                "bunyan",
                "consola",
                "signale",
                "stdout",
                "stderr",
                "Error",
                "Exception",
            ],
        ],
    ),
    (
        "no-unescaped-css-selector",
        &[&["querySelector", "closest", "matches", "cy", "page"], &["${", "+"]],
    ),
    ("no-shell-string-command", &[&["child_process"], &["exec", "spawn"]]),
    (
        "no-keyword-regex-over-source",
        &[&["\\b"], &["source", "readFile", "readText"]],
    ),
];
