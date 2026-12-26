#![allow(dead_code, reason = "each test target uses only some of these helpers")]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const MARK: &str = " //~";

pub type Files = Vec<(String, String)>;

fn folder() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("np-repeated-block-{}-{number}", std::process::id()))
}

fn place(files: &Files) -> PathBuf {
    let root = folder();
    let mut listed = String::new();
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a file in a folder")).expect("a new folder");
        std::fs::write(&path, text).expect("a written source");
        let _ = writeln!(listed, "{file}");
    }
    std::fs::write(root.join("files.txt"), listed).expect("a written list");
    root
}

pub fn findings(files: &Files) -> Vec<String> {
    let root = place(files);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--rules", "repeated-block", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .output()
        .expect("engine");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(root.join("out.json")).expect("report");
    let _ = std::fs::remove_dir_all(&root);
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let told = |it: &serde_json::Value| {
        let (file, message) = (
            it["file"].as_str().expect("file"),
            it["message"].as_str().expect("message"),
        );
        format!("{file}:{}:{} {message}", it["line"], it["column"])
    };
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(told)
        .collect()
}

fn own_step(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "orders" => "while (store.waiting()) store.next();".to_string(),
        "people" => "if (store.closed()) store.count++;".to_string(),
        other => format!("store.{other} = 1;"),
    }
}

pub fn script(name: &str, block: &str) -> (String, String) {
    let head = format!("export async function {name}(data, page, store, notify): Promise<{name}Answer> {{");
    let text = format!("{head}\n  {}\n{block}\n}}\n", own_step(name));
    (format!("src/{name}.ts"), text)
}

pub fn class(name: &str, block: &str) -> (String, String) {
    let head = "package shop;\n\nimport java.util.*;\nimport java.util.stream.*;";
    let read = "Object read(Request request, List<Row> rows, Map<String, Integer> totals)";
    let method = format!(
        "  {read} throws {name}Problem {{\n    {}\n{block}\n  }}",
        own_step(name)
    );
    let text = format!("{head}\n\nclass {name} {{\n  Store store;\n\n{method}\n}}\n");
    (format!("src/main/java/shop/{name}.java"), text)
}

fn sections(text: &str, mark: &str) -> Vec<(String, String)> {
    let (text, start) = (format!("\n{text}"), format!("\n{mark} "));
    text.split(&start)
        .skip(1)
        .map(|part| part.split_once('\n').expect("a name and a body"))
        .map(|(name, body)| (name.to_string(), format!("{body}\n")))
        .collect()
}

fn marked(files: &Files) -> Vec<String> {
    let mut places = Vec::new();
    for (file, text) in files {
        for (at, line) in text.lines().enumerate().filter(|(_, line)| line.ends_with(MARK)) {
            places.push(format!(
                "{file}:{}:{}",
                at + 1,
                line.len() - line.trim_start().len() + 1
            ));
        }
    }
    places.sort();
    places
}

fn mismatch(name: &str, files: &Files) -> Option<String> {
    let expected = marked(files);
    let plain = files
        .iter()
        .map(|(file, text)| (file.clone(), text.replace(MARK, "")))
        .collect();
    let mut found: Vec<String> = findings(&plain)
        .iter()
        .map(|told| told.split(' ').next().expect("place").to_string())
        .collect();
    found.sort();
    (found != expected).then(|| format!("{name}\n  expected {expected:?}\n  found    {found:?}"))
}

fn settle(wrong: &[String]) {
    assert!(wrong.is_empty(), "{} cases differ:\n{}", wrong.len(), wrong.join("\n"));
}

fn compare(text: &str, files: impl Fn(&str) -> Files) {
    let cases = sections(text, "===");
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(name, body)| mismatch(name, &files(body)))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} cases differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

pub fn blocks(text: &str, wrap: fn(&str, &str) -> (String, String), names: [&str; 3]) {
    let fill = |name: &&str, body: &str| wrap(name, &body.trim_end().replace("NAME", name));
    compare(text, |body| names.iter().map(|name| fill(name, body)).collect());
}

pub fn projects(text: &str) {
    compare(text, |body| sections(body, "---"));
}
