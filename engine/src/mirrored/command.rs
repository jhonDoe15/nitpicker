use super::expression::Expr;
use super::java::{self, Method, Tests};
use crate::cli::args;
use crate::engine::report;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;

const PASS: &str = "mirrored-expectations";
const RULE: &str = "test-mirrors-implementation";

type Methods = Vec<(String, usize, Option<Method>)>;

pub fn in_tests(path: &str) -> bool {
    let folders: Vec<&str> = path.split('/').collect();
    folders.windows(2).any(|pair| {
        pair[0] == "src" && (pair[1].ends_with("test") || pair[1].ends_with("Test"))
            || pair[0] == "src" && pair[1] == "testFixtures"
    })
}

fn owner<'a>(receiver: &'a Expr, name: &str, tests: &'a Tests) -> Option<&'a str> {
    match receiver {
        Expr::Name(written) if written.is_empty() => tests
            .imported
            .iter()
            .find(|(_, member)| member == name || member == "*")
            .map(|(owner, _)| owner.as_str()),
        Expr::Name(written) => match tests.types.get(written) {
            Some(declared) => Some(declared.as_str()),
            None => Some(written.as_str()),
        },
        Expr::Node(kind, _) => kind.strip_prefix("new "),
        _ => None,
    }
}

struct Project<'a> {
    root: &'a Path,
    files: HashMap<&'a str, Vec<&'a str>>,
    read: HashMap<String, Methods>,
}

impl Project<'_> {
    fn methods(&mut self, owner: &str) -> Option<&Methods> {
        let [path] = self.files.get(owner)?.as_slice() else {
            return None;
        };
        let file = self.root.join(path);
        Some(self.read.entry(owner.to_string()).or_insert_with(|| {
            let bytes = std::fs::read(file).unwrap_or_default();
            java::production(owner, &String::from_utf8_lossy(&bytes))
        }))
    }

    fn mirrored(&mut self, expected: &Expr, actual: &Expr, tests: &Tests) -> Option<String> {
        let Expr::Node(kind, parts) = actual else {
            return None;
        };
        let name = kind.strip_prefix("call ")?;
        let (receiver, arguments) = parts.split_first()?;
        let owner = owner(receiver, name, tests)?.to_string();
        let mut candidates = self
            .methods(&owner)?
            .iter()
            .filter(|(known, arity, _)| known == name && *arity == arguments.len());
        let (_, _, Some(method)) = candidates.next()? else {
            return None;
        };
        if candidates.next().is_some() {
            return None;
        }
        let returned = &method.returned;
        if returned.operations() < 2 || !returned.has_operator() {
            return None;
        }
        let bound: HashMap<String, Expr> = method
            .parameters
            .iter()
            .cloned()
            .zip(arguments.iter().cloned())
            .collect();
        returned
            .substituted(&bound)
            .same(expected)
            .then(|| method.name.clone())
    }
}

fn findings(root: &Path, listed: &[String]) -> Vec<Value> {
    let mut project = Project {
        root,
        files: HashMap::new(),
        read: HashMap::new(),
    };
    let java = listed.iter().filter(|name| name.ends_with(".java"));
    for name in java.clone().filter(|name| !in_tests(name)) {
        let stem = name.rsplit('/').next().unwrap_or(name);
        let stem = stem.trim_end_matches(".java");
        project.files.entry(stem).or_default().push(name);
    }
    let mut found = Vec::new();
    for file in java.filter(|name| in_tests(name)) {
        let Ok(bytes) = std::fs::read(root.join(file)) else {
            continue;
        };
        let tests = java::tests(&String::from_utf8_lossy(&bytes));
        let mut reported = std::collections::HashSet::new();
        for assertion in &tests.assertions {
            let Some(method) = project.mirrored(&assertion.expected, &assertion.actual, &tests)
            else {
                continue;
            };
            if !reported.insert(assertion.line) {
                continue;
            }
            let message = format!(
                "The expected value repeats how {method} computes it, so a wrong formula passes. \
                 Write the value the test expects, or derive it another way."
            );
            let at = (assertion.line, 1);
            found.push(report::finding(file, RULE, at, None, &message, Map::new()));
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
