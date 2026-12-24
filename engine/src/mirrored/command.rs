use super::expression::Expr;
use super::java::{self, Method};
use crate::cli::args;
use crate::engine::report;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;

const PASS: &str = "mirrored-expectations";
const RULE: &str = "test-mirrors-implementation";
const TEST_ROOTS: [&str; 3] = ["src/test/", "src/integrationTest/", "src/testFixtures/"];

type Production = HashMap<(String, usize), Vec<Option<Method>>>;

fn mirrors<'p>(expected: &Expr, actual: &Expr, production: &'p Production) -> Option<&'p Method> {
    let Expr::Node(kind, arguments) = actual else {
        return None;
    };
    let name = kind.strip_prefix("call ")?;
    let found = (0..=1).find_map(|receivers| {
        let arity = arguments.len().checked_sub(receivers)?;
        let candidates = production.get(&(name.to_string(), arity))?;
        let [Some(method)] = candidates.as_slice() else {
            return None;
        };
        Some((method, &arguments[receivers..]))
    });
    let (method, arguments) = found?;
    if method.returned.operations() < 2 {
        return None;
    }
    let bound: HashMap<String, Expr> = method
        .parameters
        .iter()
        .cloned()
        .zip(arguments.iter().cloned())
        .collect();
    method
        .returned
        .substituted(&bound)
        .same(expected)
        .then_some(method)
}

fn findings(root: &Path, listed: &[String]) -> Vec<Value> {
    let mut production: Production = HashMap::new();
    let mut tests = Vec::new();
    for name in listed.iter().filter(|name| name.ends_with(".java")) {
        let path = root.join(name);
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if TEST_ROOTS.iter().any(|tests| relative.contains(tests)) {
            tests.push((relative, text));
            continue;
        }
        for (method, arity, body) in java::production(&text) {
            production.entry((method, arity)).or_default().push(body);
        }
    }
    let mut found = Vec::new();
    for (file, text) in tests {
        for assertion in java::assertions(&text) {
            let Some(method) = mirrors(&assertion.expected, &assertion.actual, &production) else {
                continue;
            };
            let message = format!(
                "The expected value repeats how {name} computes it, so a wrong formula passes. \
                 Write the value the test expects, or derive it another way.",
                name = method.name
            );
            let at = (assertion.line, 1);
            found.push(report::finding(&file, RULE, at, None, &message, Map::new()));
        }
    }
    found
}

pub fn run(rest: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, rest);
    let (mut root, mut files, mut out) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => root = Some(arguments.value("--root")),
            "--files" => files = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let root = arguments.required(root, "--root");
    let files = arguments.required(files, "--files");
    let root = std::path::absolute(&root).unwrap_or_else(|_| root.clone().into());
    let listed: Vec<String> = args::lines(&files)
        .iter()
        .map(|line| line.trim().to_string())
        .collect();
    let mut report = report::header(PASS);
    report["findings"] = json!(findings(&root, &listed));
    args::emit(out.as_deref(), &report.to_string());
}
