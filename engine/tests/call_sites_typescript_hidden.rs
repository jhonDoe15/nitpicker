use serde_json::{Value, json};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn facts(files: &[(&str, &str)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-hidden-calls-{}-{run}", std::process::id()));
    let project = work.join("project");
    for (file, text) in files {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let names: Vec<&str> = files
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| !file.ends_with(".json"))
        .collect();
    let list = work.join("files.txt");
    std::fs::write(&list, names.join("\n")).expect("file list");
    let out = work.join("calls.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .args(["call-sites", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&project)
        .arg("--files")
        .arg(&list);
    assert!(command.status().expect("engine runs").success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    facts
}

fn function<'v>(facts: &'v Value, name: &str) -> &'v Value {
    let found = facts["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|found| found["name"] == name);
    found.unwrap_or_else(|| panic!("no function {name}"))
}

const SHARED: (&str, &str) = (
    "src/u.ts",
    "export function f(a?: unknown, b?: unknown) { return { a, b }; }\n",
);
const CALLED: (&str, &str) = ("src/c.ts", "import { f } from './u';\nf(1);\n");

fn seen(extra: &[(&str, &str)]) -> (Value, usize) {
    let files: Vec<(&str, &str)> = [SHARED, CALLED].into_iter().chain(extra.iter().copied()).collect();
    let facts = facts(&files);
    let found = function(&facts, "f");
    (
        found["incomplete"].clone(),
        found["calls"].as_array().expect("calls").len(),
    )
}

#[test]
fn never_takes_a_constant_from_another_scope() {
    let facts = facts(&[
        SHARED,
        (
            "src/m.ts",
            "import { f } from './u';\nimport { MODE, E } from './v';\nf(MODE, E.A);\n",
        ),
        (
            "src/v.ts",
            "export const MODE = process.env.M;\nexport const E = JSON.parse('{}');\n\
             export function other() { const MODE = 'dev'; enum E { A } return [MODE, E.A]; }\n",
        ),
    ]);
    let args = &function(&facts, "f")["calls"][0]["args"];
    assert_eq!(args, &json!([{ "kind": "opaque" }, { "kind": "opaque" }]));
}

#[test]
fn survives_constants_that_name_each_other() {
    let facts = facts(&[
        SHARED,
        ("src/a.ts", "import { B } from './b';\nexport const A = B;\n"),
        ("src/b.ts", "import { A } from './a';\nexport const B = A;\n"),
        (
            "src/m.ts",
            "import { f } from './u';\nimport { A } from './a';\nconst x: unknown = x;\nf(A, x);\n",
        ),
    ]);
    let args = &function(&facts, "f")["calls"][0]["args"];
    assert_eq!(args, &json!([{ "kind": "opaque" }, { "kind": "opaque" }]));
}

#[test]
fn finds_every_way_a_module_is_loaded() {
    let whole = json!("its module is used as a whole");
    for extra in [
        "import u = require('./u');\nu.f(2);\nexport {};\n",
        "export const g = () => jest.requireActual('./u').f(2);\n",
        "export const g = () => require(`./u`).f(3);\n",
        "export const all = import.meta.glob('./u*.ts');\n",
    ] {
        assert_eq!(seen(&[("src/d.ts", extra)]).0, whole, "{extra}");
    }
    let barrel = ("src/index.ts", "export * as users from './u';\n");
    let through = ("src/main.ts", "import * as api from './index';\napi.users.f(2);\n");
    assert_eq!(seen(&[barrel, through]).0, whole);
}

#[test]
fn follows_wrapped_default_exports_and_inner_names() {
    for wrapped in [
        "export default (g);",
        "export default g satisfies Function;",
        "export default g as any;",
    ] {
        let module = format!("function g(a: number) {{ return a; }}\n{wrapped}\n");
        let facts = facts(&[("src/u.ts", &module), ("src/c.ts", "import h from './u';\nh(2);\n")]);
        assert_eq!(
            function(&facts, "g")["calls"].as_array().expect("calls").len(),
            1,
            "{wrapped}"
        );
    }
    let recursive = facts(&[(
        "src/a.ts",
        "export const run = function self(n: number): unknown { if (n) self(n - 1); return self; };\nrun(1);\n",
    )]);
    assert_eq!(function(&recursive, "run")["incomplete"], "used as a value");
}

#[test]
fn keeps_the_list_open_for_namespaces_and_unmapped_imports() {
    let inside = facts(&[("src/n.ts", "export namespace N { export function g() {} g(); }\n")]);
    assert_eq!(function(&inside, "g")["incomplete"], "declared in a namespace");
    let unresolved = json!("imported by a path that does not resolve");
    for extra in [
        "import { f } from '$lib/u';\nf(2);\n",
        "import { f } from 'lib/u';\nf(2);\n",
    ] {
        assert_eq!(seen(&[("src/d.ts", extra)]).0, unresolved, "{extra}");
    }
    let facts = facts(&[
        (
            "src/u.ts",
            "export default function load() {}\nexport function save() {}\nexport { save as keep };\n",
        ),
        ("src/c.ts", "import load, { save } from './u';\nload();\nsave();\n"),
        (
            "src/d.ts",
            "import x from '@/nothere/u';\nimport { keep } from '../dist/u';\nx();\nkeep();\n",
        ),
    ]);
    assert_eq!(function(&facts, "load")["incomplete"], unresolved);
    assert_eq!(function(&facts, "save")["incomplete"], unresolved);
}

#[test]
fn reads_a_declaration_file_as_its_implementation_too() {
    let facts = facts(&[
        ("src/u.js", "export function g(a) { return a; }\ng(1);\n"),
        ("src/u.d.ts", "export function g(a: number): number;\n"),
        ("src/m.ts", "import { g } from './u.js';\ng(2);\n"),
    ]);
    assert_eq!(function(&facts, "g")["calls"].as_array().expect("calls").len(), 2);
}

fn calls_of(source: &str) -> Vec<Value> {
    let facts = facts(&[("src/a.ts", source)]);
    function(&facts, "f")["calls"].as_array().expect("calls").clone()
}

#[test]
fn gives_a_catch_only_where_it_runs() {
    let later = calls_of(
        "async function f() { return 1; }\n\
         export async function g() { try { return f(); } catch { return []; } }\n\
         export async function h() { try { return await f(); } catch { return []; } }\n",
    );
    assert_eq!(later[0]["catch"], Value::Null);
    assert_eq!(later[1]["catch"]["substitute"], "[]");
    let odd = calls_of(
        "function f(): number { return 1; }\nconst X = Symbol();\n\
         export function g() { try { f(); } catch { return []; } finally { return 5; } }\n\
         export function h() { try { f(); } catch { return X; } }\n\
         export async function i() { await f().catch(() => []).catch(() => { throw 1; }); }\n\
         export async function j() { await f().catch(() => { return 0; }); }\n",
    );
    assert_eq!(
        odd[0]["catch"],
        json!({ "only": true, "substitute": null, "rethrows": false, "other": true })
    );
    assert_eq!(odd[1]["catch"]["other"], true);
    assert_eq!(odd[2]["catch"]["substitute"], "[]");
    assert_eq!(odd[3]["catch"]["substitute"], "0");
}

#[test]
fn claims_nothing_after_a_spread_or_for_a_write() {
    let calls = calls_of(
        "function f(a?: unknown, b?: unknown, c?: unknown): any { return a; }\n\
         export function g(list: unknown[], u: { id: 1 }, x: any) {\n\
           f(...list, u, u.id);\n\
           String(...list, f());\n\
           [f().a] = x;\n\
           f().b++;\n\
           delete f().c;\n\
           for (f().d of x) {}\n\
         }\n",
    );
    let spread = json!([{ "kind": "spread" }, { "kind": "opaque" }, { "kind": "opaque" }]);
    assert_eq!(calls[0]["args"], spread);
    for call in &calls[1..] {
        assert_eq!(call["uses"], json!([{ "kind": "opaque" }]), "{call}");
    }
}

#[test]
fn names_a_file_only_for_a_real_function() {
    let facts = facts(&[
        (
            "src/u.ts",
            "export function h(a: unknown) {}\nexport default function take(a: unknown) {}\n",
        ),
        (
            "src/m.ts",
            "import take, { h } from './u';\nfunction f() { return 1; }\n\
             export function g() { const k = h; k(f()); take(f()); }\n",
        ),
    ]);
    let calls = function(&facts, "f")["calls"].as_array().expect("calls");
    assert_eq!(calls[0]["uses"][0]["file"], Value::Null);
    assert_eq!(calls[1]["uses"][0]["file"], "src/u.ts");
}
