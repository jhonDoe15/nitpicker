use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn run(files: &[(&str, &str)]) -> Vec<String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("np-hooks-{}-{number}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut names = Vec::new();
    for (name, source) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        std::fs::write(path, source).expect("source");
        names.push((*name).to_string());
    }
    let list = root.join("files.txt");
    let out = root.join("out.json");
    std::fs::write(&list, names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--rules", "repeated-hook-logic", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("out");
    let output: serde_json::Value = serde_json::from_str(&text).expect("json");
    let findings = output["findings"].as_array().expect("findings");
    findings
        .iter()
        .map(|found| found["data"]["subject"].as_str().expect("subject").to_string())
        .collect()
}

const HEADER: &str = "import { useState, useEffect } from 'react';\nimport { load } from './load';\n";

fn component(name: &str, body: &str) -> String {
    format!("{HEADER}export function {name}({{ id }}) {{\n{body}\n  return <div />;\n}}\n")
}

const FIRST: &str = "  const [rows, setRows] = useState([]);
  useEffect(() => {
    load(id).then((found) => setRows(found));
  }, [id]);";

const RENAMED: &str = "  const [items, setItems] = useState([]);
  useEffect(() => {
    load(id).then((next) => setItems(next));
  }, [id]);";

fn pair(first: &str, second: &str) -> Vec<String> {
    run(&[
        ("a.tsx", &component("First", first)),
        ("b.tsx", &component("Second", second)),
    ])
}

#[test]
fn reports_the_later_copy_under_other_names() {
    assert_eq!(pair(FIRST, RENAMED), ["Second: items"]);
}

#[test]
fn reports_copies_split_by_other_statements() {
    let split = FIRST.replace("  useEffect", "  const title = String(id);\n  useEffect");
    assert_eq!(pair(FIRST, &split), ["Second: rows"]);
}

#[test]
fn quiet_when_the_loader_or_a_value_differs() {
    assert!(pair(FIRST, &FIRST.replace("load(id)", "fetch(id)")).is_empty());
    assert!(pair(FIRST, &FIRST.replace("useState([])", "useState(null)")).is_empty());
}

#[test]
fn quiet_when_a_property_name_differs_in_a_shorthand() {
    let first = FIRST.replace("(found) => setRows(found)", "({ a }) => setRows(a)");
    let second = FIRST.replace("(found) => setRows(found)", "({ b }) => setRows(b)");
    assert!(pair(&first, &second).is_empty());
}

#[test]
fn quiet_when_a_local_helper_differs_between_files() {
    let with = |body: &str| {
        format!(
            "{}function shape(row) {{ {body} }}\n",
            component("Use", &FIRST.replace("setRows(found)", "setRows(shape(found))"))
        )
    };
    assert!(run(&[("a.tsx", &with("return row;")), ("b.tsx", &with("return [row];"))]).is_empty());
}

#[test]
fn quiet_for_state_without_an_effect_or_a_long_handler() {
    let toggle = "  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const show = () => {
    setOpen(true);
    setName('shown');
  };";
    assert!(pair(toggle, toggle).is_empty());
}

#[test]
fn quiet_when_the_logic_needs_a_value_built_from_its_own_state() {
    let looped = "  const [rows, setRows] = useState([]);
  const size = rows.length;
  useEffect(() => {
    load(size).then((found) => setRows(found));
  }, [size]);";
    assert!(pair(looped, looped).is_empty());
}

#[test]
fn quiet_when_a_handler_renders_or_writes_a_local() {
    let rendering = "  const [rows, setRows] = useState([]);
  const draw = () => {
    setRows([]);
    return <ul>{rows}</ul>;
  };";
    let writing = "  let seen = 0;
  const [rows, setRows] = useState([]);
  useEffect(() => {
    load(id).then((found) => setRows(found));
    seen += 1;
  }, [id]);";
    assert!(pair(rendering, rendering).is_empty());
    assert!(pair(writing, writing).is_empty());
}

#[test]
fn quiet_across_packages() {
    let manifest = "{}";
    let found = run(&[
        ("one/package.json", manifest),
        ("two/package.json", manifest),
        ("one/a.tsx", &component("First", FIRST)),
        ("two/b.tsx", &component("Second", FIRST)),
    ]);
    assert!(found.is_empty());
}

fn same(body: &str) -> Vec<String> {
    pair(body, body)
}

#[test]
fn quiet_when_assignment_shorthands_name_other_properties() {
    let with = |key: &str| {
        FIRST.replace(
            "setRows(found)",
            &format!("{{ let v; ({{ {key} }} = found); setRows(v); }}"),
        )
    };
    assert!(pair(&with("a"), &with("b")).is_empty());
}

#[test]
fn quiet_when_a_relative_path_resolves_elsewhere() {
    let body = FIRST.replace("load(id)", "import('./config')");
    let found = run(&[
        ("one/a.tsx", &component("First", &body)),
        ("two/b.tsx", &component("Second", &body)),
    ]);
    assert!(found.is_empty());
}

#[test]
fn quiet_when_a_line_break_ends_a_return() {
    let joined = FIRST.replace("setRows(found)", "{ return setRows(found) }");
    let broken = FIRST.replace("setRows(found)", "{ return\n setRows(found) }");
    assert!(pair(&joined, &broken).is_empty());
}

#[test]
fn quiet_when_a_value_comes_after_an_early_return() {
    let body = "  const [rows, setRows] = useState([]);
  if (!id) return null;
  const size = id.length;
  const save = () => {
    load(size).then((found) => setRows(found));
    load(size + 1);
  };";
    assert!(same(body).is_empty());
}

#[test]
fn quiet_when_a_statement_computes_a_value_from_the_state() {
    let assigned = "  const [rows, setRows] = useState([]);
  let size = 0;
  if (rows) size = rows.length;
  useEffect(() => {
    load(size).then((found) => setRows(found));
  }, [size]);";
    let filled = "  const [rows, setRows] = useState([]);
  const seen = new Set();
  rows.forEach((row) => seen.add(row));
  useEffect(() => {
    load(seen).then((found) => setRows(found));
  }, [id]);";
    assert!(same(assigned).is_empty());
    assert!(same(filled).is_empty());
}

#[test]
fn quiet_when_a_prop_is_written() {
    let body = "  const [rows, setRows] = useState([]);
  const next = () => {
    id += 1;
    load(id).then((found) => setRows(found));
  };";
    assert!(same(body).is_empty());
}

#[test]
fn quiet_when_another_hook_runs_between_the_effects() {
    let body = FIRST.to_string()
        + "
  useTitle(id);
  useEffect(() => {
    load(rows);
  }, [rows]);";
    assert!(same(&body).is_empty());
}

#[test]
fn treats_only_the_components_own_setters_as_plain_updates() {
    let timed = "  const [rows, setRows] = useState([]);
  const later = () => {
    setTimeout(() => setRows([]), 10);
    setInterval(() => load(rows), 10);
  };";
    assert_eq!(same(timed), ["Second: rows, later"]);
}
