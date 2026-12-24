use super::tests::{MANIFEST, names};
use serde_json::{Value, json};

/// The issues of `src/a.ts` when the entry `src/index.ts` is `index`. The expected ones are knip 6.32.3's.
fn issues(name: &str, index: &str, library: &str) -> Value {
    let files = [("package.json", MANIFEST), ("src/index.ts", index), ("src/a.ts", library)];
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

// A pattern or a local that holds `import()` names what it reads and a loader takes the default export; knip counts
// every export as used when the call is read on the spot, by a member or a `then` callback.
#[test]
fn bindings_of_dynamic_imports_name_what_they_read() {
    check(&[
        ("import-pattern", "const { a } = await import('./a');\nuse(a);\n", NUMBERS, json!({"exports": ["b"]})),
        ("import-member", "const a = (await import('./a')).a;\nuse(a);\n", NUMBERS, json!(null)),
        ("import-local", "const lib = await import('./a');\nlib.a();\n", NUMBERS, json!({"exports": ["b"]})),
        ("import-then", "import('./a').then(lib => lib.a);\n", NUMBERS, json!(null)),
        ("import-then-pattern", "import('./a').then(({ a }) => a);\n", NUMBERS, json!(null)),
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
        ("import-template", "const { a } = require(`./a`);\nuse(a);\n", NUMBERS, json!({"exports": ["b"]})),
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
        ("alias-chain", "import * as ns from './a';\nconst p = ns;\nconst q = p;\nq.a();\n", NUMBERS, json!(null)),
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
        ("space-unused", "import './a';\n", "export namespace N { export const x = 1; }\n", json!({"exports": ["N"]})),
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
    let files = [("package.json", MANIFEST), ("src/index.ts", index), ("src/job.ts", NUMBERS)];
    assert_eq!(names("flow-script", &files, json!({})), json!({}));
    let index = format!("import './job';\n{index}");
    let files = [("package.json", MANIFEST), ("src/index.ts", &index), ("src/job.ts", "export default 1;\n")];
    let found = names("flow-script-imported", &files, json!({}));
    assert!(found["handBack"][0].as_str().is_some_and(|reason| reason.contains("an entry of a call")), "{found}");
}

// The knex visitor adds the driver package of a client name to the imports of the file.
#[test]
fn a_knex_client_imports_its_driver() {
    let dir = std::env::temp_dir().join(format!("knip-knex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("db.ts");
    std::fs::write(&file, "import knex from 'knex';\nexport const db = knex({ client: 'pg' });\n").expect("write");
    let named = |knex: bool| -> Vec<String> {
        let modules = crate::typescript::resolve::Modules::shared();
        let found = super::facts(&file, super::Reading { skip_exports: false, knex }, modules).expect("facts");
        found.packages.into_iter().map(|package| package.specifier).collect()
    };
    let (on, off) = (named(true), named(false));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(on, ["knex", "pg"]);
    assert_eq!(off, ["knex"]);
}
