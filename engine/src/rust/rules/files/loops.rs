use super::value::{Context, Key, bare};
use crate::rust::bindings::Hint;
use crate::rust::rules::per_item::shape::fixed;
use crate::rust::rules::support::{PER_ELEMENT, View, callee, holder_value, receiver};

const CONSUMERS: &[&str] = &["try_for_each", "try_fold", "flat_map", "for_each_concurrent"];
const WAITS: &[&str] =
    &["recv", "recv_timeout", "blocking_recv", "sleep", "tick", "accept", "read_line", "wait", "wait_timeout", "park"];
const LIVE: &[&str] =
    &["Receiver", "Stdin", "stdin", "ChildStdout", "ChildStderr", "TcpStream", "UnixStream", "channel(", "incoming("];
const SEEKS: &[&str] = &["seek", "seek_relative", "rewind"];
const PERSISTS: &[&str] = &["flush", "sync_all", "sync_data"];

fn walked(view: &View, closure: u32) -> Option<u32> {
    let list = view.parent(closure).filter(|list| view.kind(*list) == "arguments")?;
    let call = view.parent(list)?;
    let name = callee(view, call)?;
    let over = receiver(view, call)?;
    let each = PER_ELEMENT.contains(&name) || CONSUMERS.contains(&name);
    let text = view.text(over);
    let many = [".iter()", ".iter_mut()", ".into_iter()", ".lines()", ".chars()", ".keys()", ".values()", ".."]
        .iter()
        .any(|source| text.contains(source));
    (each && many).then_some(over)
}

fn over(view: &View, around: u32) -> Option<u32> {
    match view.kind(around) {
        "for_expression" => view.field(around, "value"),
        "while_expression" => view.field(around, "condition"),
        "closure_expression" => walked(view, around),
        _ => None,
    }
}

pub fn around(view: &View, node: u32, born: Option<u32>) -> Vec<u32> {
    let mut found = Vec::new();
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        if view.kind(outer) == "function_item" || born.is_some_and(|born| view.below(outer).contains(&born)) {
            break;
        }
        let turns = match view.kind(outer) {
            "while_expression" | "loop_expression" => true,
            "for_expression" => {
                view.nodes[at as usize].field == Some("body")
                    && view.field(outer, "value").is_some_and(|value| !fixed(view, value))
            }
            "closure_expression" => walked(view, outer).is_some_and(|walked| !fixed(view, walked)),
            _ => false,
        };
        if turns {
            found.push(outer);
        }
        at = outer;
    }
    found
}

fn live(context: &Context, source: u32) -> bool {
    let view = context.view;
    let says = |text: &str| LIVE.iter().any(|word| text.contains(word));
    says(view.text(source))
        || view.below(source).filter_map(|node| context.bindings.resolve(node)).any(|binding| {
            let typed = matches!(&binding.hint, Hint::Written(written) if says(written));
            typed || holder_value(view, binding.holder).is_some_and(|value| says(view.text(value)))
        })
}

fn for_the_file(context: &Context, awaited: u32) -> bool {
    let call = bare(context.view, awaited);
    let given = receiver(context.view, call).into_iter().chain(context.arguments(call));
    given.into_iter().any(|one| context.file(one).is_some())
}

pub fn waits(context: &Context, loops: &[u32]) -> bool {
    let view = context.view;
    loops.iter().any(|around| {
        over(view, *around).is_some_and(|source| live(context, source))
            || view.below(*around).any(|node| match view.kind(node) {
                "await_expression" => view.children(node).first().is_some_and(|inner| !for_the_file(context, *inner)),
                "call_expression" => callee(view, node).is_some_and(|name| WAITS.contains(&name)),
                _ => false,
            })
    })
}

pub fn placed_on_purpose(context: &Context, loops: &[u32], key: &Key) -> bool {
    let view = context.view;
    let on_it = |around: u32, names: &[&str]| {
        view.below(around).any(|node| {
            view.kind(node) == "call_expression"
                && callee(view, node).is_some_and(|name| names.contains(&name))
                && receiver(view, node).and_then(|on| context.subject(on)).is_some_and(|on| on.key == *key)
        })
    };
    loops.first().is_some_and(|inner| on_it(*inner, PERSISTS)) || loops.iter().any(|around| on_it(*around, SEEKS))
}
