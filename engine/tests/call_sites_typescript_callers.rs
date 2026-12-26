use serde_json::Value;
use std::fmt::Write as _;
use std::process::Command;

const LIBRARY: &str = "\
export function parse(text: string) { return text ? [text] : []; }
export function remembered(all: string[]) { return all.filter(Boolean); }
export function safePath(url: string) { return url.startsWith('/') ? url : undefined; }
export function maybe(url: string) { return url.startsWith('/') ? url : undefined; }
export function mixed(url: string) { return url.startsWith('/') ? url : undefined; }
export function loaded(id: string) { return [id]; }
export function respond(body: unknown) { return JSON.stringify(body); }
export function index(all: string[]) { return new Set(all); }
export function has(all: Set<string>) { return all.size > 0; }
export function total(all: string[]) { return all.length; }
export function store(count: number) { console.log(count); }
export function names(all: string[]) { return all; }
export function useNames(all: string[]) { return all; }
export function limited(all: string[]) { return all; }
export function cut(all: string[], size: number) { return all.slice(0, size); }
export function same(all: string[]) { return all; }
export function sized(all: string[], size: number) { return all.slice(0, size); }
export function twice(all: string[]) { return all; }
export function once(all: string[]) { return all; }
export function guarded(all: string[]) { return all; }
export function early(all: string[]) { return all; }
export function attempted(all: string[]) { return all; }
export function either(all: string[]) { return all; }
export function looped(all: string[]) { return all; }
export function tested(all: string[]) { return all; }
export function empty(url: string) { return url ? url : undefined; }
export function absent(url: string) { return url ? url : undefined; }
export function sometimes(url: string) { return url ? url : undefined; }
export function clean(all: string[]) { return all.filter(Boolean); }
export function clean2(all: string[]) { return all.filter(Boolean); }
export function clean3(all: string[]) { return all.filter(Boolean); }
export function clean4(all: string[]) { return all.filter(Boolean); }
export function clean5(all: string[]) { return all.filter(Boolean); }
export function clean6(all: string[]) { return all.length > 0; }
export function kept(all: string[]) { return all; }
export default function tidy(all: string[]) { return all.filter(Boolean); }
";

const CALLER: &str = "\
import * as unused from './none';
import { cut, has, index, limited, loaded, maybe, mixed, names, once, parse, remembered, respond } from './library';
import { safePath, same, sized, store, total, twice, useNames } from './library';
export function runNAME(text: string, rows: string[], size: number) {
  const kept = remembered(parse(text));
  const path = safePath(text) ?? '/';
  const other = maybe(text) ?? undefined;
  const different = mixed(text) ?? 'NAME';
  const body = respond(loaded(text));
  const again = respond(rows);
  const more = respond(size);
  const known = index(rows);
  const found = rows.filter(() => has(known));
  store(total(rows));
  const shown = useNames(names(rows));
  const short = cut(limited(rows), size);
  const fixed = sized(same(rows), 3);
  const held = twice(rows);
  const both = once(held).concat(held);
  return [kept, path, other, different, body, again, more, found, shown, short, fixed, both];
}
";

const RESULTS: &str = "\
export function useOrders() { const load = () => 1; return { orders: [1], load, retry: load }; }
export function whole() { return { a: 1, b: 2 }; }
export function spread(more: object) { return { a: 1, b: 2, ...more }; }
export function stated(): { a: number; b: number } { return { a: 1, b: 2 }; }
export function union(ok: boolean) { return ok ? { ok, value: 1 } : { ok, error: 2 }; }
export function either(ok: boolean) { if (ok) { return { ok, value: 1 }; } return { ok, error: 2 }; }
export function perhaps(ok: boolean) { if (!ok) { return null; } return { a: 1, b: 2 }; }
export async function later() { return { a: 1, b: 2 }; }
export async function chained() { return { a: 1, b: 2 }; }
export function tried() { return { a: 1, b: 2 }; }
export function rest() { return { a: 1, b: 2, c: 3 }; }
export function dropped() { return { a: 1, b: 2 }; }
export function shownInTemplate() { return { a: 1, b: 2 }; }
export function useful() { return { a: 1, b: 2 }; }
export function reading() { return { a: 1, b: 2, go() { return this.b; } }; }
export function getting() { return { a: 1, get b() { return this.a; } }; }
export function counting() { return { a: 1, b: 2, go: function () { return () => this.b; } }; }
export function plainMethod() { return { a: 1, b: 2, go() { return 3; } }; }
export function foreign() { return { a: 1, b: 2 }; }
";

const READER: &str = "\
import { chained, dropped, either, later, perhaps, rest, shownInTemplate, spread, stated, tried } from './results';
import { counting, foreign, getting, plainMethod, reading } from './results';
import { union, useful, useOrders, whole } from './results';
export async function read(send: (value: unknown) => void) {
  const { orders, load } = useOrders();
  load();
  const all = whole();
  send(all);
  send(all.a);
  send(spread({}).a);
  send(stated().a);
  send(union(true).ok);
  send(either(true).ok);
  const found = perhaps(true);
  if (found) { send(found.a); }
  send((await later()).a);
  chained().then(({ a }) => send(a));
  send(tried().a);
  const { a, ...others } = rest();
  dropped();
  send([reading().go(), getting().b, counting().go(), plainMethod().go()]);
  send([foreign().a, foreign().toString()]);
  send(shownInTemplate().a);
  const { a: first, b: second } = useful();
  return [orders, a, others, first, second];
}
";

const BRANCHES: &str = "\
import tidy, { absent, attempted, clean, clean2, clean3, clean4, clean5, clean6, early, either } from './library';
import { empty, guarded, kept, looped, sometimes, tested } from './library';
export function branch(rows: string[], on: boolean, text: string) {
  const one = guarded(rows);
  if (on) { console.log(clean(one)); }
  const three = attempted(rows);
  try { console.log(clean3(three)); } catch { console.log('failed'); }
  const four = clean4(on ? either(rows) : []);
  const five = looped(rows);
  for (const row of rows) { console.log(row, clean5(five)); }
  const six = tested(rows);
  if (clean6(six)) { console.log('some'); }
  const seven = (on && sometimes(text)) || '/';
  const shown = [four, seven, empty(text) || 'none', absent(text) ?? null, tidy(kept(rows))];
  const two = early(rows);
  if (!on) { return shown; }
  return [shown, clean2(two)];
}
";

fn facts(work: &std::path::Path, files: &[(&str, String)], tests: &str) -> Value {
    std::fs::create_dir_all(work.join("src")).expect("folder");
    let mut listed = String::new();
    for (name, text) in files {
        std::fs::write(work.join(name), text).expect("source");
        let _ = writeln!(listed, "{name}");
    }
    std::fs::write(work.join("files.txt"), listed).expect("list");
    std::fs::write(work.join("tests.txt"), tests).expect("tests");
    let out = work.join("calls.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["call-sites", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(work)
        .arg("--files")
        .arg(work.join("files.txt"))
        .arg("--tests")
        .arg(work.join("tests.txt"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(work).expect("clean up");
    facts
}

fn folder(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()))
}

fn steps(facts: &Value) -> Vec<String> {
    let rows = facts["repeatedSteps"].as_array().expect("steps");
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let described = rows.iter().map(|row| {
        let step = &row["step"];
        format!("{} {}{}", text(&row["name"]), text(&step["value"]), text(&step["into"]))
    });
    described.collect()
}

fn callers(count: usize) -> Vec<(&'static str, String)> {
    let names = ["src/one.ts", "src/two.ts", "src/three.ts"];
    let mut files = vec![
        ("src/library.ts", LIBRARY.to_string()),
        ("src/none.ts", "export {};".to_string()),
    ];
    files.extend(names.iter().take(count).map(|name| {
        let short = name.trim_start_matches("src/").trim_end_matches(".ts");
        (*name, CALLER.replace("NAME", short))
    }));
    files
}

#[test]
fn lists_the_step_every_caller_repeats() {
    let found = facts(&folder("steps"), &callers(3), "");
    assert_eq!(steps(&found), vec!["parse remembered", "safePath '/'", "same sized"]);
}

#[test]
fn needs_three_production_callers() {
    assert!(steps(&facts(&folder("two-steps"), &callers(2), "")).is_empty());
    assert!(steps(&facts(&folder("test-steps"), &callers(3), "src/three.ts")).is_empty());
}

#[test]
fn leaves_out_a_step_some_path_skips() {
    let mut files = vec![("src/library.ts", LIBRARY.to_string())];
    files.extend(["src/one.ts", "src/two.ts", "src/three.ts"].map(|name| (name, BRANCHES.to_string())));
    let found = facts(&folder("branches"), &files, "");
    assert_eq!(steps(&found), vec!["tested clean6", "empty 'none'", "kept tidy"]);
}

#[test]
fn needs_callers_in_two_files_and_none_in_a_template() {
    let one = "import { empty } from './library';\n\
        export const all = [empty('a') || '', empty('b') || '', empty('c') || ''];\n";
    let library = ("src/library.ts", LIBRARY.to_string());
    let single = facts(
        &folder("one-file"),
        &[library.clone(), ("src/one.ts", one.to_string())],
        "",
    );
    assert!(steps(&single).is_empty());
    let page = format!("<script setup lang=\"ts\">\n{one}</script>\n<template>{{{{ all }}}}</template>\n");
    let files = [
        library,
        ("src/one.ts", one.to_string()),
        ("src/two.ts", one.to_string()),
    ];
    assert_eq!(steps(&facts(&folder("two-files"), &files, "")), vec!["empty ''"]);
    let templated = [files.as_slice(), &[("src/Page.vue", page)]].concat();
    assert!(steps(&facts(&folder("templated"), &templated, "")).is_empty());
}

#[test]
fn lists_the_fields_no_caller_reads() {
    let template = "<script setup lang=\"ts\">\nimport { shownInTemplate } from './results';\n\
        const shown = shownInTemplate();\n</script>\n<template>{{ shown.b }}</template>\n";
    let test = "import { tried } from './results';\nconsole.log(tried().b);\n";
    let files = [
        ("src/results.ts", RESULTS.to_string()),
        ("src/reader.ts", READER.to_string()),
        ("src/Page.vue", template.to_string()),
        ("src/results.test.ts", test.to_string()),
    ];
    let found = facts(&folder("fields"), &files, "src/results.test.ts");
    let rows = found["unreadFields"].as_array().expect("fields");
    let listed: Vec<String> = rows
        .iter()
        .map(|row| format!("{} {}", row["name"].as_str().unwrap_or(""), row["fields"]))
        .collect();
    assert_eq!(
        listed,
        vec![
            "useOrders [\"retry\"]",
            "perhaps [\"b\"]",
            "later [\"b\"]",
            "plainMethod [\"a\",\"b\"]"
        ]
    );
}

#[test]
fn tells_enums_of_the_same_name_in_different_files_apart() {
    let library = ("src/library.ts", LIBRARY.to_string());
    let declared = "enum Mode { Default = 'NAME' }\n";
    let caller = "import { empty } from './library';\nexport const chosen = () => empty('NAME') ?? Mode.Default;\n";
    let own = ["one", "two", "three"].map(|name| (name, format!("{declared}{caller}").replace("NAME", name)));
    let shared = ["one", "two", "three"].map(|name| {
        let head = if name == "one" {
            "export enum Mode { Default = 'one' }\n"
        } else {
            "import { Mode } from './one';\n"
        };
        (name, format!("{head}{caller}").replace("NAME", name))
    });
    let found = |folder_name: &str, callers: [(&str, String); 3]| {
        let paths = callers.map(|(name, text)| (format!("src/{name}.ts"), text));
        let mut files = vec![library.clone()];
        files.extend(paths.iter().map(|(name, text)| (name.as_str(), text.clone())));
        steps(&facts(&folder(folder_name), &files, ""))
    };
    assert!(found("own-enums", own).is_empty());
    assert_eq!(found("shared-enum", shared), vec!["empty Mode.Default"]);
}
