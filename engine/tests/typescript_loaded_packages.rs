//! Which packages of the manifest the engine finds loaded by a name that no import spells out.
mod loaded_support;

use loaded_support::found;
use std::time::{Duration, Instant};

const MANIFEST: &str = r#"{
  "dependencies": { "left-pad": "1", "@acme/runner-a": "1", "@acme/runner-b": "1" },
  "devDependencies": { "plugin-one": "1", "plugin-two": "1", "spare": "1" }
}"#;
const REQUIRE: &str = "import { createRequire, findPackageJSON } from 'node:module';\nimport path from 'node:path';\n\
                       const load = createRequire(import.meta.url);\n";

fn packages(files: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
    let all: Vec<(&str, &str)> = [("package.json", MANIFEST)]
        .into_iter()
        .chain(files.iter().copied())
        .collect();
    found("typescript-loaded-packages", "packages", &all)
}

fn in_main(code: &str) -> Vec<String> {
    packages(&[("src/main.ts", &format!("{REQUIRE}{code}\n"))])
        .into_iter()
        .flat_map(|(_, names)| names)
        .collect()
}

fn check(cases: &[(&str, &str)], expected: &[&str]) {
    for (form, code) in cases {
        assert_eq!(in_main(code), expected, "{form}");
    }
}

#[test]
fn a_name_that_goes_to_what_loads_a_package_is_loaded() {
    let cases = [
        ("constant", "const N = 'left-pad'; await import(N);"),
        ("part of a package", "const N = 'left-pad/lib/x.js'; load(N);"),
        ("resolved", "const N = 'left-pad'; load.resolve(N);"),
        (
            "resolved by the module",
            "const N = 'left-pad'; import.meta.resolve(N);",
        ),
        (
            "made on the spot",
            "const N = 'left-pad'; createRequire(import.meta.url)(N);",
        ),
        (
            "resolved on the spot",
            "const N = 'left-pad'; createRequire(import.meta.url).resolve(`${N}/package.json`);",
        ),
        ("manifest", "const N = 'left-pad'; findPackageJSON(N, import.meta.url);"),
        ("in a list", "for (const n of ['left-pad']) load(n);"),
        ("list handed on", "['left-pad'].map(load);"),
        (
            "installed folder",
            "const N = 'left-pad'; path.join(root, 'node_modules', N, 'bin.js');",
        ),
        (
            "fixed installed folder",
            "path.join(root, 'node_modules/left-pad/bin.js');",
        ),
        (
            "template",
            "const N = 'left-pad'; const at = `${root}/node_modules/${N}/bin.js`;",
        ),
        (
            "place of a list",
            "const T = { a: ['left-pad', 'spare'], b: ['x'] }; load(T[k][0]);",
        ),
        (
            "place of a list that grows",
            "const L = []; L.push('left-pad'); load(L[0]);",
        ),
        ("fixed template", "const at = `${root}/node_modules/left-pad/bin.js`;"),
    ];
    check(&cases, &["left-pad"]);
}

#[test]
fn every_entry_of_a_table_is_loaded() {
    let both = ["@acme/runner-a", "@acme/runner-b"];
    let table = "const T = { a: '@acme/runner-a', b: '@acme/runner-b' };";
    let nested = "const T = { a: { name: '@acme/runner-a' }, b: { name: '@acme/runner-b' } };";
    let keyed = "const T = { '@acme/runner-a': 1, '@acme/runner-b': 2 };";
    let cases = [
        ("picked", format!("{table} load(T[kind]);")),
        (
            "picked frozen",
            "const T = Object.freeze({ a: '@acme/runner-a', b: '@acme/runner-b' }); load(T[k]);".into(),
        ),
        ("values", format!("{table} for (const n of Object.values(T)) load(n);")),
        ("field", format!("{nested} load(T[kind].name);")),
        ("keys", format!("{keyed} for (const n of Object.keys(T)) load(n);")),
        (
            "pairs",
            format!("{keyed} for (const [n] of Object.entries(T)) load(n);"),
        ),
        (
            "values of pairs",
            format!("{table} for (const [, n] of Object.entries(T)) load(n);"),
        ),
        ("open end", "load(`@acme/runner-${kind}`);".into()),
    ];
    for (form, code) in &cases {
        assert_eq!(in_main(code), both, "{form}");
    }
    check(
        &[
            ("one key", &format!("{table} load(T.a);")),
            ("fixed key", &format!("{table} load(T['a']);")),
        ],
        &both[..1],
    );
}

#[test]
fn a_function_of_the_project_hands_the_name_on() {
    let find = "import { findPackageJSON } from 'node:module';\nexport function manifestOf(name) {\n  return findPackageJSON(name, import.meta.url);\n}\n";
    let wrap = "import { manifestOf } from './find.ts';\nexport const installed = (name, options) => manifestOf(name) ?? options.bin;\n";
    let main = "import { installed } from './wrap.ts';\ninstalled('left-pad', { bin: 'x.js' });\n";
    let answer = packages(&[("src/find.ts", find), ("src/wrap.ts", wrap), ("src/main.ts", main)]);
    assert_eq!(answer, [("src/main.ts".to_string(), vec!["left-pad".to_string()])]);
    let parse = "import { createRequire } from 'node:module';\nexport function parseWith(name: string, text: string) {\n  return createRequire(import.meta.url)(name).parse(text);\n}\n";
    let main = "import { parseWith } from './parse.ts';\nparseWith('left-pad', '');\n";
    let answer = packages(&[("src/parse.ts", parse), ("src/main.ts", main)]);
    assert_eq!(answer, [("src/main.ts".to_string(), vec!["left-pad".to_string()])]);
}

#[test]
fn a_function_with_overloads_hands_the_name_on() {
    let cases = [
        (
            "function",
            "function f(name: string, at: string): string;\nfunction f(name: string): string;\nfunction f(name: string, at?: string): string { return load(name) }\nf('left-pad');",
        ),
        (
            "method",
            "class Loader { run(name: string, at: string): string; run(name: string) { return load(name); } }\nnew Loader().run('left-pad');",
        ),
    ];
    check(&cases, &["left-pad"]);
}

#[test]
fn a_constant_of_another_module_is_read() {
    let use_it = "import { NAMES } from './index.ts';\nfor (const name of NAMES) await import(name);\n";
    let exported = [
        "export const NAMES = ['plugin-one'];\n",
        "const NAMES = ['plugin-one'];\nexport { NAMES };\n",
        "const list = ['plugin-one'];\nexport { list as NAMES };\n",
    ];
    for names in exported {
        for index in ["export { NAMES } from './names.ts';\n", "export * from './names.ts';\n"] {
            let answer = packages(&[
                ("src/names.ts", names),
                ("src/index.ts", index),
                ("src/main.ts", use_it),
            ]);
            assert_eq!(
                answer,
                [("src/main.ts".to_string(), vec!["plugin-one".to_string()])],
                "{names}{index}"
            );
        }
    }
    let ring = [
        ("src/names.ts", "export { NAMES } from './index.ts';\n"),
        ("src/index.ts", "export { NAMES } from './names.ts';\n"),
        ("src/main.ts", use_it),
    ];
    assert_eq!(packages(&ring), [], "ring");
}

#[test]
fn a_name_that_loads_nothing_is_not_loaded() {
    let cases = [
        ("printed", "console.log('spare');"),
        ("listed", "export const NAMES = ['spare'];"),
        ("resolved by something else", "resolver.resolve('spare');"),
        ("path of that name", "const N = './spare'; await import(N);"),
        ("start of the name", "const N = 'spa'; await import(N);"),
        ("longer name", "const N = 'spare-part'; await import(N);"),
        ("unknown name", "await import(name);"),
        ("command line", "await import(process.argv[2]);"),
        ("folder of a like name", "path.join(root, 'my_node_modules', 'spare');"),
        (
            "text that names the folder",
            "for (const n of ['spare']) console.log(`Delete ./node_modules/${n} by hand`);",
        ),
        (
            "pattern",
            "export const ignored = ['spare'].map((n) => `**/node_modules/${n}/**`);",
        ),
        (
            "another place of a list",
            "const T = { a: ['x', 'spare'] }; load(T[k][0]);",
        ),
        ("another place of one list", "const L = ['x', 'spare']; load(L[0]);"),
        (
            "require of a parameter",
            "export function run(require) { require('spare'); }",
        ),
    ];
    check(&cases, &[]);
}

#[test]
fn names_that_double_at_each_step_are_read_in_a_moment() {
    let doubled: String = (0..60)
        .map(|at| format!("const n{} = flag ? n{at} : `${{n{at}}}`;\n", at + 1))
        .collect();
    let calls: String = (0..40)
        .map(|at| format!("const f{0} = (n) => {{ f{at}(n); f{at}(n); }};\n", at + 1))
        .collect();
    let tables: String = (0..60)
        .map(|at| format!("const t{} = {{ a: t{at}[k], b: t{at}[l] }};\n", at + 1))
        .collect();
    let started = Instant::now();
    assert_eq!(
        in_main(&format!("const n0 = 'left-pad';\n{doubled}load(n4);\nload(n60);")),
        ["left-pad"],
        "names"
    );
    in_main(&format!("const f0 = (n) => load(n);\n{calls}f40('left-pad');"));
    in_main(&format!("const t0 = {{ a: 'left-pad' }};\n{tables}load(t60[k]);"));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}
