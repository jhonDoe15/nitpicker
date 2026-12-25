use serde_json::{Value, json};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn facts_with(files: &[(&str, &str)], options: &[(&str, &str)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-call-sites-{}-{run}", std::process::id()));
    let project = work.join("project");
    for (file, text) in files {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    std::fs::create_dir_all(&project).expect("project");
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
    for (flag, text) in options {
        let file = work.join(flag.trim_start_matches('-'));
        std::fs::write(&file, text).expect("option");
        command.arg(flag).arg(file);
    }
    assert!(command.status().expect("engine runs").success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    facts
}

fn facts(files: &[(&str, &str)]) -> Value {
    facts_with(files, &[])
}

fn function<'v>(facts: &'v Value, name: &str) -> &'v Value {
    let found = facts["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|found| found["name"] == name);
    found.unwrap_or_else(|| panic!("no function {name}"))
}

fn uses(facts: &Value, name: &str) -> Vec<Value> {
    let calls = function(facts, name)["calls"].as_array().expect("calls");
    calls.iter().map(|call| call["uses"].clone()).collect()
}

#[test]
fn gives_the_constants_and_derived_values_each_call_passes() {
    let facts = facts(&[
        (
            "src/a.ts",
            "import { LIMIT, Mode } from './b';\n\
             function offset(start: number, lines: number[], mode?: string) { return lines; }\n\
             export function run(order: { id: string }, rest: number[]) {\n\
               offset(0, rest, Mode.Fast);\n\
               offset(LIMIT, rest, order);\n\
               offset(order, order.id);\n\
               offset(...rest);\n\
             }\n",
        ),
        (
            "src/b.ts",
            "export const LIMIT = -5;\nexport enum Mode { Fast, Slow }\n",
        ),
    ]);
    let offset = function(&facts, "offset");
    assert_eq!(offset["incomplete"], Value::Null);
    let calls = offset["calls"].as_array().expect("calls");
    let constant = |value: &str| json!({ "kind": "constant", "value": value });
    let opaque = json!({ "kind": "opaque" });
    assert_eq!(calls[0]["args"], json!([constant("0"), opaque, constant("Mode.Fast")]));
    assert_eq!(calls[1]["args"], json!([constant("-5"), opaque, opaque]));
    assert_eq!(
        calls[2]["args"],
        json!([opaque, { "kind": "derived", "from": 0, "path": ["id"] }])
    );
    assert_eq!(calls[3]["args"], json!([{ "kind": "spread" }]));
    assert_eq!(calls[0]["caller"], "run");
}

#[test]
fn says_what_each_caller_does_with_the_result() {
    let facts = facts(&[(
        "src/a.ts",
        "function load(): string[] | null { return null; }\n\
         export async function run(log: (value: unknown) => void) {\n\
           load();\n\
           await load();\n\
           const unread = load();\n\
           load()?.sort();\n\
           const length = load()!.length;\n\
           const all = load() ?? [];\n\
           if (load() === null) return;\n\
           log(load());\n\
           const kept = { value: load() };\n\
           return load();\n\
         }\n\
         export const direct = () => load();\n",
    )]);
    assert_eq!(
        uses(&facts, "load"),
        [
            json!([]),
            json!([]),
            json!([]),
            json!([{ "kind": "method", "name": "sort", "constants": [] }]),
            json!([{ "kind": "field", "name": "length" }]),
            json!([{ "kind": "default", "operator": "??", "value": "[]" }]),
            json!([{ "kind": "check", "against": "null" }]),
            json!([{ "kind": "passed", "into": "log", "file": null, "position": 0, "others": [] }]),
            json!([{ "kind": "opaque" }]),
            json!([{ "kind": "returned" }]),
            json!([{ "kind": "returned" }]),
        ]
    );
}

#[test]
fn says_what_the_enclosing_catch_gives_instead() {
    let facts = facts(&[(
        "src/a.ts",
        "function read(): number { return 1; }\n\
         export function run() {\n\
           try { return read(); } catch { return 0; }\n\
         }\n\
         export function logged() {\n\
           try { read(); read(); } catch (error) { console.error(error); throw error; }\n\
         }\n\
         export const promised = async () => await read().catch(() => null);\n",
    )]);
    let calls = function(&facts, "read")["calls"].as_array().expect("calls");
    assert_eq!(
        calls[0]["catch"],
        json!({ "only": true, "substitute": "0", "rethrows": false, "other": false })
    );
    assert_eq!(
        calls[1]["catch"],
        json!({ "only": false, "substitute": null, "rethrows": true, "other": true })
    );
    assert_eq!(calls[3]["catch"]["substitute"], "null");
    assert_eq!(calls[3]["uses"], json!([{ "kind": "returned" }]));
}

#[test]
fn follows_imports_and_re_exports_across_files() {
    let facts = facts(&[
        (
            "src/math/add.ts",
            "export function add(left: number, right = 1) { return left + right; }\n",
        ),
        ("src/math/index.ts", "export * from './add';\n"),
        (
            "src/a.ts",
            "import { add as plus } from './math';\nexport const two = plus(1);\n",
        ),
        (
            "src/b.ts",
            "import * as math from './math';\nexport const three = math.add(1, 2);\n",
        ),
    ]);
    let add = function(&facts, "add");
    assert_eq!(add["incomplete"], Value::Null);
    assert_eq!(add["exported"], true);
    let files: Vec<&Value> = add["calls"]
        .as_array()
        .expect("calls")
        .iter()
        .map(|call| &call["file"])
        .collect();
    assert_eq!(files, ["src/a.ts", "src/b.ts"]);
    assert_eq!(
        add["params"][1],
        json!({ "name": "right", "optional": true, "rest": false })
    );
}

fn reason(files: &[(&str, &str)], name: &str) -> Value {
    function(&facts(files), name)["incomplete"].clone()
}

#[test]
fn keeps_the_caller_list_open_when_a_caller_could_be_hidden() {
    let shared = ("src/a.ts", "export function f() {}\n");
    let called = ("src/b.ts", "import { f } from './a';\nf();\nexport {};\n");
    let held = ("src/c.ts", "import { f } from './a';\nexport const list = [f];\n");
    assert_eq!(reason(&[shared, called, held], "f"), "used as a value");
    let whole = (
        "src/c.ts",
        "import * as all from './a';\nexport const keys = Object.keys(all);\n",
    );
    assert_eq!(reason(&[shared, called, whole], "f"), "its module is used as a whole");
    let late = ("src/c.ts", "export const load = () => import('./a');\n");
    assert_eq!(reason(&[shared, called, late], "f"), "its module is used as a whole");
    let typed = (
        "src/c.ts",
        "function g() { return 1; }\nexport type G = ReturnType<typeof g>;\ng();\n",
    );
    assert_eq!(reason(&[typed], "g"), "used as a type");
    let lost = ("src/c.ts", "import { f } from './a.gen';\nf(\n");
    assert_eq!(
        reason(&[shared, called, lost], "f"),
        "named by a file that was not read"
    );
    let unresolved = ("src/c.ts", "import { f } from '@/missing';\nf();\n");
    assert_eq!(
        reason(&[shared, called, unresolved], "f"),
        "imported by a path that does not resolve"
    );
    let script = ("src/c.js", "function g() {}\ng();\n");
    assert_eq!(reason(&[script], "g"), "declared in a file that is not a module");
}

#[test]
fn keeps_published_framework_and_test_only_functions_open() {
    let index = ("lib/index.ts", "export * from './a';\n");
    let shared = ("lib/a.ts", "export function f() {}\n");
    let called = ("lib/b.ts", "import { f } from './a';\nf();\n");
    let packages = r#"[{ "name": "lib", "dir": "lib", "entries": ["lib/index.ts"] }]"#;
    let published = facts_with(&[index, shared, called], &[("--packages", packages)]);
    assert_eq!(function(&published, "f")["incomplete"], "published");
    let framework = facts_with(&[shared, called], &[("--entries", "lib/a.ts")]);
    assert_eq!(function(&framework, "f")["incomplete"], "called by a framework or tool");
    let tested = facts_with(&[shared, called], &[("--tests", "lib/b.ts")]);
    assert_eq!(function(&tested, "f")["incomplete"], "only tests call it");
}

#[test]
fn lists_library_calls_with_the_member_reached() {
    let manifest = ("package.json", r#"{ "dependencies": { "axios": "1" } }"#);
    let facts = facts(&[
        manifest,
        (
            "src/http.ts",
            "import axios from 'axios';\n\
         import { readFile } from 'node:fs/promises';\n\
         import type { Stats } from 'node:fs';\n\
         const api = axios.create({ timeout: 1 });\n\
         export async function load(url: string): Promise<Stats> {\n\
           await api.get(url);\n\
           return readFile(url, 'utf8') as never;\n\
         }\n",
        ),
    ]);
    let library = facts["library"].as_array().expect("library");
    let listed: Vec<(&str, &str)> = library
        .iter()
        .map(|call| {
            (
                call["package"].as_str().expect("package"),
                call["member"].as_str().expect("member"),
            )
        })
        .collect();
    assert_eq!(listed, [("axios", "create"), ("axios", "get"), ("node:fs", "readFile")]);
    assert_eq!(library[2]["args"][1], json!({ "kind": "constant", "value": "'utf8'" }));
}

#[test]
fn says_whether_a_declared_return_type_is_used_elsewhere() {
    let facts = facts(&[(
        "src/a.ts",
        "interface Own { a: number }\n\
         export interface Shared { a: number }\n\
         export function own(): Own { return { a: 1 }; }\n\
         export function shared(): Shared { return { a: 1 }; }\n\
         export function inline(): { a: number } { return { a: 1 }; }\n",
    )]);
    assert_eq!(function(&facts, "own")["returnType"]["shared"], false);
    assert_eq!(function(&facts, "shared")["returnType"]["shared"], true);
    assert_eq!(function(&facts, "inline")["returnType"]["named"], false);
}

#[test]
fn counts_references_through_types_and_namespace_re_exports() {
    let shared = ("src/a.ts", "export function f() { return 1; }\n");
    let called = ("src/b.ts", "import { f } from './a';\nf();\n");
    let typed = (
        "src/c.ts",
        "import type { f } from './a';\nexport type F = ReturnType<typeof f>;\n",
    );
    assert_eq!(reason(&[shared, called, typed], "f"), "used as a type");
    let copied = ("src/c.ts", "export type A = typeof import('./a');\n");
    assert_eq!(reason(&[shared, called, copied], "f"), "its module is used as a whole");
    let barrel = ("src/index.ts", "export * as tools from './a';\n");
    let through = ("src/d.ts", "import { tools } from './index';\ntools.f();\n");
    let found = facts(&[shared, barrel, through]);
    assert_eq!(function(&found, "f")["incomplete"], Value::Null);
    assert_eq!(function(&found, "f")["calls"].as_array().expect("calls").len(), 1);
    let passed_on = ("src/index.ts", "import g from './g';\nexport default g;\n");
    let declared = ("src/g.ts", "export default function g() {}\n");
    let user = ("src/u.ts", "import h from './index';\nh();\n");
    let found = facts(&[declared, passed_on, user]);
    assert_eq!(function(&found, "g")["calls"].as_array().expect("calls").len(), 1);
}
