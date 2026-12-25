use super::uses_tokio;
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Bindings;
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::per_item::shape::deferred::{in_package, skipped_file};
use crate::rust::rules::shape::attribute_paths;
use crate::rust::rules::support::{View, callee, in_test, outer_function, receiver, report};

const ID: &str = "no-blocking-call-in-async";

const SLEEP: &str = "std::thread::sleep";

const COMMAND: &str = "std::process::Command::new";

const RUNS: &[&str] = &["output", "status"];

const WAITS: &[&str] = &["wait", "wait_with_output"];

const BY_HAND: &[&str] = &[
    "bench",
    "benches",
    "benchmark",
    "bin",
    "cli",
    "cmd",
    "demo",
    "e2e",
    "example",
    "examples",
    "test",
    "tests",
    "xtask",
];

const COMMANDS: &[&str] = &["command", "commands"];

pub struct BlockingCallInAsync;

fn run_by_hand(file: &SourceFile) -> bool {
    let (root, inside) = in_package(file);
    let window_commands = model_of(file).dependency("tauri").is_some();
    let by_hand = |word: &str| BY_HAND.contains(&word) || COMMANDS.contains(&word) && !window_commands;
    let folders = inside
        .parent()
        .into_iter()
        .flat_map(|folder| folder.components())
        .map(std::path::Component::as_os_str);
    let named = root.and_then(|root| root.file_name()).into_iter().chain(folders);
    named
        .map(|name| name.to_string_lossy())
        .any(|name| name.split(['-', '_']).any(by_hand))
        || inside.file_stem().is_some_and(|name| by_hand(&name.to_string_lossy()))
}

fn command(view: &View, bindings: &Bindings, call: u32) -> bool {
    let mut at = Some(call);
    let mut named = false;
    while let Some(node) = at {
        at = match view.kind(node) {
            "call_expression" => match receiver(view, node) {
                Some(on) => Some(on),
                None => return resolved(view, node).is_some_and(|path| path == COMMAND),
            },
            "try_expression" | "parenthesized_expression" => view.children(node).first().copied(),
            "identifier" if !named => {
                named = true;
                let holder = bindings.resolve(node).map(|binding| binding.holder);
                let taken = holder.filter(|holder| view.kind(*holder) == "let_declaration");
                taken.and_then(|holder| view.field(holder, "value"))
            }
            _ => None,
        };
    }
    false
}

fn stopped(view: &View, call: u32, child: u32) -> bool {
    let ends = |node: u32| {
        matches!(callee(view, node), Some("kill" | "try_wait" | "start_kill"))
            && receiver(view, node).is_some_and(|on| view.text(on) == view.text(child))
    };
    let mut calls = outer_function(view, call)
        .into_iter()
        .flat_map(|function| view.below(function));
    calls.any(|node| view.kind(node) == "call_expression" && ends(node))
}

fn blocks(view: &View, bindings: &Bindings, call: u32) -> Option<String> {
    let Some(on) = receiver(view, call) else {
        return (resolved(view, call)? == SLEEP).then(|| {
            "`std::thread::sleep` stops this Tokio worker thread, so no other task on it runs until it returns. Use \
             `tokio::time::sleep(..).await`."
                .to_string()
        });
    };
    let name = callee(view, call)?;
    let runs = RUNS.contains(&name) || WAITS.contains(&name) && !stopped(view, call, on);
    let awaited = view
        .parent(call)
        .is_some_and(|outer| view.kind(outer) == "await_expression");
    (runs && !awaited && command(view, bindings, on)).then(|| {
        format!(
            "`{name}()` of `std::process::Command` stops this Tokio worker thread until the program ends, so no other \
             task on it runs. Use `tokio::process::Command` and `.await` it."
        )
    })
}

fn talks_to_terminal(view: &View, call: u32) -> bool {
    let printed = |node: u32| {
        view.field(node, "macro")
            .is_some_and(|name| view.text(name).contains("print"))
    };
    outer_function(view, call)
        .is_some_and(|function| view.text(function).contains("ProgressBar") || view.below(function).any(printed))
}

fn starts_runtime(view: &View, body: u32) -> bool {
    let outer = view
        .parent(body)
        .filter(|list| view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list));
    outer.and_then(|call| callee(view, call)) == Some("block_on")
        || attribute_paths(view, body)
            .iter()
            .any(|path| path.rsplit("::").next() == Some("main"))
}

impl FileRule for BlockingCallInAsync {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let candidate = file.text.contains("async") && (file.text.contains("sleep") || file.text.contains("Command"));
        if !candidate || skipped_file(file) || run_by_hand(file) || !uses_tokio(file) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            let Some(body) = bindings.body(call).filter(|body| body.is_async) else {
                continue;
            };
            if starts_runtime(&view, body.node) || in_test(&view, call) {
                continue;
            }
            if let Some(message) = blocks(&view, &bindings, call).filter(|_| !talks_to_terminal(&view, call)) {
                report(&view, call, ID, message, out);
            }
        }
    }
}
