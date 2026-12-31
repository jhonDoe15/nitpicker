//! Rules about repeated work, caches, checks on values, collections and class members.
use super::super::Words;

const LOOKUPS: &[&str] = &["getSymbolAtLocation", "getTypeAtLocation", "getTypeOfSymbolAtLocation"];

pub const WORDS: Words = &[
    (
        "@typescript-eslint/no-unused-private-class-members",
        &[&["class"], &["private", "#"]],
    ),
    ("no-accumulating-spread", &[&["..."]]),
    ("no-boolean-flag-parameter", &[&["boolean", "true", "false"]]),
    ("no-cache-per-inner-unit", &[&["cache", "memo", "shared"]]),
    ("no-constant-lookup-in-loop", &[&["getElement", "querySelector", "URL"]]),
    (
        "no-costly-collection-form",
        &[&[
            "for",
            "map",
            "set",
            "groupBy",
            "fromEntries",
            "includes",
            "indexOf",
            "some",
            "filter",
            "find",
            "sort",
        ]],
    ),
    // The rule folds the long s to an s.
    (
        "no-depth-only-worklist",
        &[
            &["push", "unshift"],
            &["depth", "level", "hops", "distance", "hop\u{17f}", "di\u{17f}tance"],
        ],
    ),
    ("no-filtered-positional-pairing", &[&["filter", "push"]]),
    ("no-full-list-for-early-answer", &[&["filter", "map", "reverse"]]),
    (
        "no-incomplete-cache-key",
        &[&["set", "queryKey"], &["get", "has", "queryFn"]],
    ),
    ("no-inconsistent-comparator", &[&["sort"]]),
    ("no-index-bound-off-by-one", &[&["length", "size", "count"]]),
    (
        "no-key-list-lookup",
        &[&["includes", "some"], &["keys", "Array", "..."]],
    ),
    (
        "no-mismatched-precondition-message",
        &[&["throw", "assert", "invariant"]],
    ),
    ("no-nan-only-check", &[&["isNaN"]]),
    ("no-negative-count", &[&["repeat", "Array"]]),
    ("no-null-branch-fall-through", &[&["null", "undefined", "void"]]),
    (
        "no-overlapping-typescript-programs",
        &[
            &["typescript"],
            &[
                "createProgram",
                "createWatchProgram",
                "createLanguageService",
                "createSemanticDiagnosticsBuilderProgram",
            ],
        ],
    ),
    (
        "no-package-lookup-per-item",
        &[
            &["createRequire", "findPackageJSON", "resolve"],
            &["require", "findPackageJSON", "meta"],
        ],
    ),
    ("no-pair-generator-per-cell", &[&["yield"]]),
    (
        "no-pattern-compiled-in-loop",
        &[&["minimatch", "picomatch", "micromatch", "matchesGlob"]],
    ),
    ("no-per-item-cache-growth", &[&["Map"], &["set"], &["get"]]),
    ("no-prefix-without-boundary", &[&["startsWith", "endsWith"]]),
    ("no-read-all-before-pass", &[&["readFile", "readJson"]]),
    (
        "no-repeated-keyed-scan",
        &[&["every", "filter", "find", "some"], &["get"]],
    ),
    (
        "no-repeated-parse-per-item",
        &[&["exec", "match", "replace", "split", "parse"]],
    ),
    (
        "no-scan-per-call-over-fixed-collection",
        &[&["find", "some", "filter", "for"]],
    ),
    ("no-shared-stateful-regex", &[&["test", "exec", "match", "replace"]]),
    (
        "no-shrinking-worklist-join",
        &[
            &["push", "unshift"],
            &["join", "merge", "union", "meet", "widen"],
            &["delete", "clear", "splice"],
        ],
    ),
    (
        "no-stat-per-listed-entry",
        &[&["readdir"], &["stat"], &["isDirectory", "isFile", "isSymbolicLink"]],
    ),
    (
        "no-subtree-search-per-ancestor",
        &[
            &["parent"],
            &[
                "descendants",
                "findAll",
                "forEachChild",
                "getElementsBy",
                "querySelector",
                "traverse",
                "childNodes",
                "children",
            ],
        ],
    ),
    ("no-type-lookup-per-node", &[LOOKUPS]),
    ("no-unanchored-affix-replace", &[&["replace"]]),
    ("no-unhandled-url-parse", &[&["URL", "decodeURI"]]),
    (
        "no-wasted-collection-step",
        &[&["filter", "find", "flat", "Promise", "...", "some", "every"]],
    ),
    (
        "reusable-object-per-call",
        &[&[
            "Intl",
            "ajv",
            "zod",
            "handlebars",
            "ejs",
            "lodash",
            "markdown-it",
            "toLocale",
            "localeCompare",
        ]],
    ),
];
