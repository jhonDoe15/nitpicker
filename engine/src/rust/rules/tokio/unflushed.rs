use super::{in_tokio, uses_tokio};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{Binding, Bindings};
use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, arguments, callee, in_test, receiver, report};

const ID: &str = "no-unflushed-async-writer";

const PASSES: &[&str] = &[
    "unwrap",
    "expect",
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
];

const FILES: &[&str] = &[
    "tokio::fs::File::create",
    "tokio::fs::File::create_new",
    "tokio::fs::File::from_std",
];

const OPTIONS: &[&str] = &["tokio::fs::OpenOptions::new", "tokio::fs::File::options"];

const BUFFERS: &[&str] = &[
    "tokio::io::BufWriter::new",
    "tokio::io::BufWriter::with_capacity",
    "tokio::io::BufStream::new",
    "tokio::io::BufStream::with_capacity",
];

const FINISHES: &[&str] = &["flush", "shutdown", "sync_all", "sync_data", "into_std"];

const LOOKS: &[&str] = &["metadata", "set_permissions", "get_ref", "buffer", "into_inner"];

pub struct UnflushedAsyncWriter;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Writer {
    File,
    Buffer,
}

#[derive(Default)]
struct Uses {
    writes: Vec<u32>,
    finishes: Vec<u32>,
    let_go: bool,
}

fn made(view: &View, value: u32) -> Option<Writer> {
    let mut at = value;
    loop {
        at = match view.kind(at) {
            "try_expression" | "await_expression" | "parenthesized_expression" => *view.children(at).first()?,
            "match_expression" => view.field(at, "value")?,
            "call_expression" if callee(view, at).is_some_and(|name| PASSES.contains(&name)) => receiver(view, at)?,
            _ => break,
        };
    }
    if view.kind(at) != "call_expression" {
        return None;
    }
    let mut root = at;
    while let Some(inner) = receiver(view, root) {
        root = inner;
    }
    let path = resolved(view, root)?;
    let path = in_tokio(&path)?;
    let opened = callee(view, at) == Some("open") && OPTIONS.contains(&path);
    if opened || root == at && FILES.contains(&path) {
        return Some(Writer::File);
    }
    (root == at && BUFFERS.contains(&path)).then_some(Writer::Buffer)
}

fn uses(view: &View, bindings: &Bindings, binding: &Binding, body: u32) -> Uses {
    let mut uses = Uses::default();
    let read = |node: u32| bindings.resolve(node).is_some_and(|read| read.node == binding.node);
    let mut used: Vec<u32> = view.below(body).filter(|node| read(*node)).collect();
    used.sort_unstable();
    for node in used {
        classify(view, node, &mut uses);
    }
    uses
}

fn copies(path: &str) -> bool {
    in_tokio(path).is_some_and(|path| path.starts_with("tokio::io::copy"))
}

fn classify(view: &View, node: u32, uses: &mut Uses) {
    let Some(parent) = view.parent(node) else { return };
    if view.kind(parent) == "field_expression" && view.field(parent, "value") == Some(node) {
        let call = view
            .parent(parent)
            .filter(|call| view.field(*call, "function") == Some(parent));
        let method = call.and_then(|call| callee(view, call)).unwrap_or_default();
        match call {
            Some(call) if FINISHES.contains(&method) => uses.finishes.push(call),
            Some(call) if method.starts_with("write") => uses.writes.push(call),
            Some(_) if LOOKS.contains(&method) => {}
            _ => uses.let_go = true,
        }
        return;
    }
    let mut at = node;
    while let Some(outer) = view
        .parent(at)
        .filter(|outer| view.kind(*outer) == "reference_expression")
    {
        at = outer;
    }
    let list = view.parent(at).filter(|list| view.kind(*list) == "arguments");
    let Some(call) = list.and_then(|list| view.parent(list)) else {
        uses.let_go = true;
        return;
    };
    let copied = at != node && resolved(view, call).is_some_and(|path| copies(&path));
    if copied {
        uses.finishes.push(call);
    } else if callee(view, call) != Some("drop") || arguments(view, call).len() != 1 {
        uses.let_go = true;
    }
}

fn endless(view: &View, bindings: &Bindings, write: u32) -> bool {
    bindings.in_loop(write).is_some_and(|around| {
        let ends = |node: u32| matches!(view.kind(node), "break_expression" | "return_expression");
        view.kind(around.node) == "loop_expression" && !view.below(around.node).any(ends)
    })
}

fn comes_round(view: &View, bindings: &Bindings, finish: u32, write: u32) -> bool {
    let mut around = bindings.in_loop(finish);
    while let Some(turns) = around {
        if view.below(turns.node).any(|node| node == write) {
            return true;
        }
        around = bindings.in_loop(turns.node);
    }
    false
}

fn left_unfinished(view: &View, bindings: &Bindings, uses: &Uses) -> Option<u32> {
    let last = *uses.writes.last().filter(|_| !uses.let_go)?;
    let start = |node: u32| view.nodes[node as usize].start;
    let finished = |call: &u32| start(*call) > start(last) || comes_round(view, bindings, *call, last);
    (!uses.finishes.iter().any(finished) && !endless(view, bindings, last)).then_some(last)
}

fn message(name: &str, writer: Writer) -> String {
    match writer {
        Writer::File => format!(
            "The last write to `{name}` still runs on another thread when `{name}` is dropped: its error is never \
             reported, and whoever opens the file next can find it short. Call `{name}.flush().await` after it."
        ),
        Writer::Buffer => format!(
            "`{name}` is dropped without `flush().await`: Tokio's buffered writers cannot flush on drop, so the bytes \
             still in the buffer are lost."
        ),
    }
}

impl FileRule for UnflushedAsyncWriter {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains(".write") || skipped_file(file) || !uses_tokio(file) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        for binding in bindings
            .all()
            .iter()
            .filter(|binding| view.kind(binding.holder) == "let_declaration")
        {
            if view.field(binding.holder, "pattern") != Some(binding.node) || in_test(&view, binding.holder) {
                continue;
            }
            let Some(writer) = view.field(binding.holder, "value").and_then(|value| made(&view, value)) else {
                continue;
            };
            let Some(body) = bindings.body(binding.holder) else {
                continue;
            };
            let uses = uses(&view, &bindings, binding, body.node);
            if let Some(last) = left_unfinished(&view, &bindings, &uses) {
                report(&view, last, ID, message(&binding.name, writer), out);
            }
        }
    }
}
