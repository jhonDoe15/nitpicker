use super::guards::bounded;
use super::sources::{DEPTH, Tainted, tainted};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Bindings;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, arguments, callee, in_test, receiver, report};
use std::fmt::Write as _;

const ID: &str = "no-unbounded-input-allocation";

const COLLECTIONS: &[&str] = &[
    "Vec",
    "VecDeque",
    "String",
    "BytesMut",
    "HashMap",
    "HashSet",
    "BinaryHeap",
];

const GROWS: &[&str] = &["reserve", "reserve_exact", "resize"];

pub struct UnboundedInputAllocation;

fn size(view: &View, node: u32) -> Option<u32> {
    match view.kind(node) {
        "call_expression" => {
            let name = callee(view, node)?;
            let given = arguments(view, node);
            if name == "with_capacity" || name == "zeroed" {
                let function = view.text(view.field(node, "function")?);
                let mut owners = function
                    .split("::")
                    .map(|part| part.split('<').next().unwrap_or_default());
                return owners
                    .any(|owner| COLLECTIONS.contains(&owner))
                    .then(|| given.first().copied())
                    .flatten();
            }
            (GROWS.contains(&name) && receiver(view, node).is_some())
                .then(|| given.first().copied())
                .flatten()
        }
        "macro_invocation" => {
            let named = view.field(node, "macro").is_some_and(|name| view.text(name) == "vec");
            let list = *view.children(node).last()?;
            (named && view.marks(list) == "repeat")
                .then(|| view.children(list).last().copied())
                .flatten()
        }
        _ => None,
    }
}

impl FileRule for UnboundedInputAllocation {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if skipped_file(file) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        for node in view.all() {
            let Some(size) = size(&view, node) else { continue };
            if in_test(&view, node) {
                continue;
            }
            let Some(found) = unbounded(&view, &bindings, node, size) else {
                continue;
            };
            let mut message = format!(
                "`{}` reads the number that sizes this allocation and nothing bounds it, so a huge value from a \
                 peer or a damaged file makes the process allocate that much: reject a size over a limit first.",
                found.source
            );
            if let Some(less) = found.subtracted {
                let _ = write!(
                    message,
                    " `{}` also underflows when the number is too small.",
                    view.text(less)
                );
            }
            report(&view, node, ID, message, out);
        }
    }
}

fn unbounded(view: &View, bindings: &Bindings, sink: u32, size: u32) -> Option<Tainted> {
    let found = tainted(view, bindings, size, DEPTH)?;
    let body = bindings.body(sink)?;
    (!bounded(view, bindings, body.node, sink, &found.held)).then_some(found)
}
