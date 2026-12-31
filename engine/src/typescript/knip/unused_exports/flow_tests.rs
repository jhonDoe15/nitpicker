use super::tests::{MANIFEST, answer, names};
use crate::typescript::knip::resolve::Resolver;
use serde_json::{Value, json};

/// The issues of `src/a.ts` when the entry `src/index.ts` is `index`. The expected ones are knip 6.32.3's.
fn issues(name: &str, index: &str, library: &str) -> Value {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", index),
        ("src/a.ts", library),
    ];
    names(&format!("flow-{name}"), &files, json!({}))["src/a.ts"].clone()
}

fn check(cases: &[(&str, &str, &str, Value)]) {
    for (name, index, library, expected) in cases {
        assert_eq!(issues(name, index, library), *expected, "{name}");
    }
}

const NUMBERS: &str = "export const a = 1;\nexport const b = 2;\n";
const WITH_DEFAULT: &str = "export const a = 1;\nexport const b = 2;\nexport default 3;\n";
const LETTERS: &str = "export enum E { A, B }\n";

// What `import()` is bound to decides which names are used: a pattern, a member, a `then` callback, a whole namespace
// or a loader, which takes the default export.
#[test]
fn bindings_of_dynamic_imports_name_what_they_read() {
    check(&[
        (
            "import-pattern",
            "const { a } = await import('./a');\nuse(a);\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "import-member",
            "const a = (await import('./a')).a;\nuse(a);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "import-local",
            "const lib = await import('./a');\nlib.a();\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "import-then",
            "import('./a').then(lib => lib.a);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "import-then-pattern",
            "import('./a').then(({ a }) => a);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "import-all",
            "const [lib] = await Promise.all([import('./a')]);\nlib.a();\n",
            NUMBERS,
            json!({"exports": ["a", "b"]}),
        ),
        (
            "import-lazy",
            "const View = React.lazy(() => import('./a'));\nuse(View);\n",
            WITH_DEFAULT,
            json!({"exports": ["a", "b"]}),
        ),
        (
            "import-lazy-named",
            "const View = lazy(() => import('./a').then(lib => ({ default: lib.a })));\nuse(View);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "import-template",
            "const { a } = require(`./a`);\nuse(a);\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
    ]);
}

// A local that is given an import, or holds it in an object, uses the members it is read by.
#[test]
fn aliases_of_an_import_reach_its_members() {
    check(&[
        (
            "alias-alias",
            "import { E } from './a';\nconst p = E;\nconsole.log(p.A);\n",
            LETTERS,
            json!({"enumMembers": ["B"]}),
        ),
        (
            "alias-chain",
            "import * as ns from './a';\nconst p = ns;\nconst q = p;\nq.a();\n",
            NUMBERS,
            json!(null),
        ),
        (
            "alias-member",
            "import * as ns from './a';\nconst { E: { A } } = ns;\nuse(A);\n",
            LETTERS,
            json!({"enumMembers": ["A", "B"]}),
        ),
        (
            "alias-object",
            "import * as ns from './a';\nconst box = { ns };\nbox.ns.a();\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "alias-spread",
            "import { E } from './a';\nconsole.log({ ...E });\n",
            LETTERS,
            json!({"enumMembers": ["A", "B"]}),
        ),
        (
            "alias-namespace-alias",
            "import * as ns from './a';\nimport p = ns.E;\nuse(p.A);\n",
            LETTERS,
            json!({"enumMembers": ["A", "B"]}),
        ),
    ]);
}

// A parameter, a caught error, a loop binding or a declaration of a block hides the import of the same name; a
// parameter property and a destructured catch do not.
#[test]
fn a_local_name_hides_the_import_it_shares() {
    check(&[
        (
            "hidden-parameter",
            "import * as ns from './a';\nns.a();\nfunction f(ns) { ns.b(); }\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "hidden-property",
            "import * as ns from './a';\nns.a();\nclass C { constructor(private ns) { ns.b(); } }\n",
            NUMBERS,
            json!(null),
        ),
        (
            "hidden-catch",
            "import * as ns from './a';\nns.a();\ntry {} catch (ns) { ns.b(); }\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "hidden-catch-pattern",
            "import * as ns from './a';\nns.a();\ntry {} catch ({ ns }) { ns.b(); }\n",
            NUMBERS,
            json!(null),
        ),
        (
            "hidden-loop",
            "import * as ns from './a';\nns.a();\nfor (const ns of list) { ns.b(); }\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "hidden-enum",
            "import { E } from './a';\nconsole.log(E.A);\nfunction f(E) { E.B; }\n",
            LETTERS,
            json!({"enumMembers": ["B"]}),
        ),
        (
            "hidden-block",
            "import * as ns from './a';\nns.a();\n{ const ns = 1; ns.b(); }\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
    ]);
}

// An exported namespace that is used has `namespaceMembers`; one nothing imports is an unused export.
#[test]
fn namespaces_report_the_members_nothing_reads() {
    check(&[
        (
            "space-members",
            "import { N } from './a';\nN.x;\n",
            "export namespace N { export const x = 1; export const y = 2; }\n",
            json!({"namespaceMembers": ["y"]}),
        ),
        (
            "space-unused",
            "import './a';\n",
            "export namespace N { export const x = 1; }\n",
            json!({"exports": ["N"]}),
        ),
        (
            "space-own-file",
            "import { N } from './a';\nN.x;\n",
            "export namespace N { export const x = 1; export const y = 2; }\nN.y;\n",
            json!(null),
        ),
        (
            "space-whole",
            "import { N } from './a';\nuse(N);\n",
            "export namespace N { export const x = 1; }\n",
            json!({"namespaceMembers": ["x"]}),
        ),
    ]);
}

// A computed member, a rest, a loop or an exported object use a namespace import whole; types name members.
#[test]
fn whole_and_partial_uses_of_a_namespace_import() {
    check(&[
        (
            "whole-heritage",
            "import * as ns from './a';\ninterface P extends ns.I {}\nclass Q implements ns.J {}\nuse(P, Q);\n",
            "export interface I {}\nexport interface J {}\nexport interface K {}\n",
            json!({"types": ["K"]}),
        ),
        (
            "whole-computed",
            "import * as ns from './a';\nns[key];\n",
            NUMBERS,
            json!(null),
        ),
        (
            "whole-rest",
            "import * as ns from './a';\nconst { a, ...rest } = ns;\nuse(a, rest);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "whole-loop",
            "import * as ns from './a';\nfor (const key in ns) use(key);\n",
            NUMBERS,
            json!(null),
        ),
        (
            "whole-conditional",
            "import * as ns from './a';\nconst p = test ? ns : other;\np.a();\n",
            NUMBERS,
            json!({"exports": ["b"]}),
        ),
        (
            "whole-spread-export",
            "import * as ns from './a';\nexport const all = { ...ns };\n",
            NUMBERS,
            json!(null),
        ),
        (
            "whole-default-export",
            "import * as ns from './a';\nexport default ns;\n",
            NUMBERS,
            json!({"exports": ["a", "b"]}),
        ),
        (
            "whole-assignment",
            "import * as ns from './a';\nexport = ns;\n",
            NUMBERS,
            json!(null),
        ),
        (
            "whole-require",
            "import ns = require('./a');\nns.a();\n",
            NUMBERS,
            json!({"exports": ["a", "b"]}),
        ),
    ]);
}

// A namespace declared twice, or next to a class, lists each unused member once.
#[test]
fn declarations_that_share_a_name_report_once() {
    check(&[
        (
            "merged-twice",
            "import { N } from './a';\nN.x;\n",
            "export namespace N { export const x = 1; export type y = 1; }\nexport namespace N { export type y = 2; export const z = 1; }\n",
            json!({"namespaceMembers": ["y", "z"]}),
        ),
        (
            "merged-class",
            "import { N } from './a';\nnew N();\nN.x;\n",
            "export class N {}\nexport namespace N { export const x = 1; export const y = 1; }\n",
            json!({"namespaceMembers": ["y"]}),
        ),
    ]);
}

// The module record lists `export { d as e }` of a default import `d` under `d`, which a namespace import of the same
// name elsewhere picks up: the entry file then re-exports every member.
#[test]
fn a_re_exported_default_import_goes_by_its_local_name() {
    let index = "import './b';\nimport lib from './a';\nexport { lib as other };\n";
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", index),
        ("src/b.ts", "const { b, ...lib } = await import('./a');\n"),
        ("src/a.ts", NUMBERS),
    ];
    assert_eq!(names("flow-recorded", &files, json!({})), json!({}));
}

// A script that a call runs is an entry file, so its exports are not reported, unless an import read it first.
#[test]
fn a_script_of_a_call_is_an_entry() {
    let index = "import { execSync } from 'node:child_process';\nexecSync('node ./job.ts');\n";
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", index),
        ("src/job.ts", NUMBERS),
    ];
    assert_eq!(names("flow-script", &files, json!({})), json!({}));
}

// knip reads a file once: one that the walk comes to before a call makes it an entry has its exports read.
#[test]
fn a_call_makes_an_entry_only_of_a_file_not_read_yet() {
    let caller = "import { execSync } from 'node:child_process';\nexecSync('node ./job.ts');\n";
    let job = "export const a = 1;\nexport default a;\n";
    let found = |name: &str, index: &str| {
        let files = [
            ("package.json", MANIFEST),
            ("src/index.ts", index),
            ("src/caller.ts", caller),
            ("src/mid.ts", "import './job';\n"),
            ("src/job.ts", job),
        ];
        names(name, &files, json!({}))["src/job.ts"].clone()
    };
    assert_eq!(found("flow-same", &format!("import './job';\n{caller}")), json!(null));
    assert_eq!(
        found("flow-before", "import './caller';\nimport './mid';\n"),
        json!(null)
    );
    let later = found("flow-after", "import './job';\nimport './caller';\n");
    assert_eq!(later, json!({"duplicates": ["a|default"]}));
}

// The knex visitor adds the driver package of a client name to the imports of the file.
#[test]
fn a_knex_client_imports_its_driver() {
    let dir = std::env::temp_dir().join(format!("knip-knex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("db.ts");
    std::fs::write(
        &file,
        "import knex from 'knex';\nexport const db = knex({ client: 'pg' });\n",
    )
    .expect("write");
    let named = |knex: bool| -> Vec<String> {
        let resolver = Resolver::new(&dir.to_string_lossy(), &json!({})).expect("resolver");
        let found = super::facts(
            &file,
            super::Reading {
                skip_exports: false,
                knex,
                globs: false,
            },
            &resolver,
        )
        .expect("facts");
        found.packages.into_iter().map(|package| package.specifier).collect()
    };
    let (on, off) = (named(true), named(false));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(on, ["knex", "pg"]);
    assert_eq!(off, ["knex"]);
}

// knip reads an overload of a default function as an unknown default export at `function`, not at its name.
#[test]
fn an_overloaded_default_export_starts_at_function() {
    let library = "export default function f(a: string): void;\nexport default function f(a: any) {}\n";
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\n"),
        ("src/a.ts", library),
    ];
    let found = answer("flow-overload", &files, &json!({}));
    let expected = json!([{ "name": "default", "line": 1, "col": 16, "pos": 15 }]);
    assert_eq!(found["issues"][0]["exports"], expected);
}

// knip's parser takes neither JSX nor types in a `.js` file and has no tree of one that holds them, so no export of it either.
#[test]
fn a_js_file_with_jsx_has_no_exports() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a.js';\n"),
        ("src/a.js", "export const App = () => <p />;\n"),
    ];
    assert_eq!(answer("flow-jsx", &files, &json!({})), json!({ "issues": [] }));
}
