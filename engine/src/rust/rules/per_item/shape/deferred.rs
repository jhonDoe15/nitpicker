use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, attributes, callee, outer_function};
use std::collections::HashMap;
use std::path::Path;

const ONCE: &[&str] = &[
    "LazyLock",
    "OnceLock",
    "Lazy",
    "OnceCell",
    "get_or_init",
    "get_or_try_init",
    "get_or_insert_with",
    "or_insert_with",
    "or_insert_with_key",
    "lazy_static",
];
const KEPT: &[&str] = &["cached", "memoize", "once"];
const APART: &[&str] = &["tests", "benches", "examples"];

pub fn in_package(file: &SourceFile) -> (Option<&Path>, &Path) {
    let path = Path::new(&file.path);
    let root = path
        .ancestors()
        .skip(1)
        .find(|folder| folder.join("Cargo.toml").is_file());
    (root, root.and_then(|root| path.strip_prefix(root).ok()).unwrap_or(path))
}

pub fn skipped_file(file: &SourceFile) -> bool {
    let (_, within) = in_package(file);
    within
        .components()
        .next()
        .is_some_and(|first| APART.iter().any(|apart| first.as_os_str() == *apart))
}

pub fn spawned_here(view: &View, node: u32) -> bool {
    view.parent(node)
        .filter(|list| view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list))
        .is_some_and(|call| callee(view, call).is_some_and(|name| name.starts_with("spawn")))
}

pub fn once(view: &View, node: u32) -> bool {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        match view.kind(outer) {
            "const_item" | "static_item" => return true,
            "call_expression" | "macro_invocation" => {
                let head = view.field(outer, "function").or_else(|| view.field(outer, "macro"));
                if head.is_some_and(|head| ONCE.iter().any(|name| view.text(head).contains(name))) {
                    return true;
                }
            }
            _ => {}
        }
        at = view.parent(outer);
    }
    false
}

pub fn deferred(view: &View, node: u32) -> bool {
    let mut at = Some(node);
    while let Some(inner) = at {
        if spawned_here(view, inner) {
            return true;
        }
        at = view.parent(inner);
    }
    once(view, node)
}

#[derive(Default)]
pub struct Memo(HashMap<u32, (bool, bool, Option<u32>)>);

impl Memo {
    pub fn covers(&mut self, view: &View, call: u32) -> bool {
        let Some(function) = outer_function(view, call) else {
            return false;
        };
        let (always, after_return, returned) = *self.0.entry(function).or_insert_with(|| read(view, function));
        let start = view.nodes[call as usize].start;
        always || after_return && returned.is_some_and(|node| view.nodes[node as usize].end < start)
    }
}

fn read(view: &View, function: u32) -> (bool, bool, Option<u32>) {
    let annotated = attributes(view, function).iter().any(|attribute| {
        let name = attribute
            .trim_start_matches("#[")
            .split(['(', ']'])
            .next()
            .unwrap_or_default();
        name.split("::").any(|part| KEPT.contains(&part))
    });
    let returned = view
        .below(function)
        .filter(|node| view.kind(*node) == "return_expression")
        .min_by_key(|node| view.nodes[*node as usize].end);
    let text = view.text(function).to_ascii_lowercase();
    let always = annotated
        || ["get_or_init", "get_or_try_init", "get_with"]
            .iter()
            .any(|name| text.contains(name));
    (always, text.contains("cache") || text.contains("memo"), returned)
}

const TOOLING: &[&str] = &[
    "testing",
    "testkit",
    "test-kit",
    "test-util",
    "test-utils",
    "test_utils",
    "testutils",
    "test-support",
    "test_support",
    "smoke",
    "smoke-test",
    "smoke-tests",
    "e2e",
    "e2e-tests",
    "integration-tests",
    "integration_tests",
];

pub fn test_tooling(file: &SourceFile) -> bool {
    let (root, within) = in_package(file);
    let named = |part: &Path| {
        let name = part.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        TOOLING.contains(&name) || name.ends_with("-tests") || name.ends_with("-test-utils")
    };
    let packages = root.into_iter().flat_map(|root| root.ancestors().take(2));
    packages.chain(within.ancestors().skip(1)).any(named)
}
