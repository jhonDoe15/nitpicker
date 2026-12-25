use crate::rust::bindings::{Binding, Bindings, Hint, Typer};
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::support::{View, arguments, callee, holder_value, outer_function, receiver};

const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "request"];

const GETS: &[&str] = &["reqwest::get", "reqwest::blocking::get"];

const PASSES: &[&str] = &[
    "unwrap",
    "expect",
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
    "change_context",
    "attach_printable",
    "attach_printable_lazy",
    "into_diagnostic",
    "inspect_err",
];

const OTHER_CLIENTS: &[&str] = &[
    "reqwest-middleware",
    "gloo-net",
    "awc",
    "worker",
    "opensearch",
    "elasticsearch",
];

pub fn passes(view: &View, node: u32) -> bool {
    view.kind(node) == "call_expression" && callee(view, node).is_some_and(|name| PASSES.contains(&name))
}

pub fn unchecked(view: &View, response: u32) -> bool {
    let bindings = view.bindings();
    let mut at = response;
    loop {
        at = match view.kind(at) {
            "try_expression" | "await_expression" | "parenthesized_expression" => match view.children(at).first() {
                Some(inner) => *inner,
                None => return false,
            },
            "call_expression" if passes(view, at) => match receiver(view, at) {
                Some(inner) => inner,
                None => return false,
            },
            "call_expression" => match limited(view, at) {
                Some(inner) => inner,
                None => return sent(view, &bindings, at),
            },
            "match_expression" => match unpacked(view, at) {
                Some(inner) => inner,
                None => return false,
            },
            "identifier" => match bindings
                .resolve(at)
                .and_then(|binding| only_value(view, &bindings, binding))
            {
                Some(value) => value,
                None => return false,
            },
            _ => return false,
        };
    }
}

fn limited(view: &View, call: u32) -> Option<u32> {
    let named = resolved(view, call).is_some_and(|path| path == "tokio::time::timeout");
    arguments(view, call).get(1).copied().filter(|_| named)
}

fn unpacked(view: &View, choice: u32) -> Option<u32> {
    let block = view.field(choice, "body")?;
    let arms = view.children(block).iter();
    let answers: Vec<&u32> = arms.filter(|arm| !pattern(view, **arm).starts_with("Err")).collect();
    let [answer] = answers.as_slice() else { return None };
    let kept = view.field(**answer, "value").map(|value| view.text(value))?;
    (pattern(view, **answer) == format!("Ok({kept})"))
        .then(|| view.field(choice, "value"))
        .flatten()
}

fn pattern<'f>(view: &View<'f>, arm: u32) -> &'f str {
    view.field(arm, "pattern").map_or("", |pattern| view.text(pattern))
}

fn only_value(view: &View, bindings: &Bindings, binding: &Binding) -> Option<u32> {
    let pattern = view.field(binding.holder, "pattern")?;
    let written = view.text(pattern).replace("mut ", "");
    let whole = written == binding.name && view.kind(binding.holder) != "match_arm";
    let plain = whole || written == format!("Ok({})", binding.name);
    let uses = view
        .below(outer_function(view, binding.node)?)
        .filter(|node| *node != binding.node && bindings.resolve(*node).is_some_and(|read| read.node == binding.node));
    let once = uses.take(2).count() == 1;
    (plain && once && !answered_elsewhere(view, binding.holder))
        .then(|| holder_value(view, binding.holder))
        .flatten()
}

fn answered_elsewhere(view: &View, holder: u32) -> bool {
    if view.kind(holder) != "match_arm" {
        return false;
    }
    let arms = view
        .parent(holder)
        .map(|block| view.children(block))
        .unwrap_or_default();
    arms.iter().filter(|arm| pattern(view, **arm).starts_with("Ok")).count() > 1
}

fn sent(view: &View, bindings: &Bindings, call: u32) -> bool {
    let name = callee(view, call).unwrap_or_default();
    let given = arguments(view, call).len();
    match receiver(view, call) {
        Some(request) if name == "send" && given == 0 => built(view, bindings, request),
        Some(client) if name == "execute" && given == 1 => client_of(view, bindings, client) == Some(true),
        Some(_) => false,
        None => resolved(view, call).is_some_and(|path| GETS.contains(&path.as_str())),
    }
}

fn built(view: &View, bindings: &Bindings, request: u32) -> bool {
    let mut at = request;
    loop {
        if view.kind(at) == "identifier" {
            let Some(binding) = bindings.resolve(at) else {
                return false;
            };
            if let Hint::Written(written) = &binding.hint {
                return written.contains("RequestBuilder") && !foreign(view, written);
            }
            match holder_value(view, binding.holder).filter(|_| view.kind(binding.holder) == "let_declaration") {
                Some(value) => at = value,
                None => return false,
            }
            continue;
        }
        if matches!(view.kind(at), "try_expression" | "parenthesized_expression") {
            let Some(inner) = view.children(at).first() else {
                return false;
            };
            at = *inner;
            continue;
        }
        if view.kind(at) != "call_expression" {
            return false;
        }
        let Some(inner) = receiver(view, at) else {
            return returns_builder(view, bindings, at);
        };
        let verb = callee(view, at).is_some_and(|name| VERBS.contains(&name)) && !arguments(view, at).is_empty();
        if verb {
            return client_of(view, bindings, inner).unwrap_or_else(|| !other_client(view));
        }
        if returns_builder(view, bindings, at) {
            return true;
        }
        at = inner;
    }
}

fn returns_builder(view: &View, bindings: &Bindings, call: u32) -> bool {
    hint(view, bindings, call).is_some_and(|written| written.contains("RequestBuilder") && !foreign(view, &written))
}

fn hint(view: &View, bindings: &Bindings, node: u32) -> Option<String> {
    let known = |read: u32| {
        bindings
            .resolve(read)
            .map_or(Hint::Unknown, |binding| binding.hint.clone())
    };
    match Typer::new(view).value(node, &known) {
        Hint::Written(written) => Some(written),
        _ => None,
    }
}

fn client_of(view: &View, bindings: &Bindings, client: u32) -> Option<bool> {
    let written = hint(view, bindings, client)?;
    Some(written.contains("reqwest::") && !foreign(view, &written))
}

fn foreign(view: &View, written: &str) -> bool {
    written.contains("middleware") || !written.contains("reqwest::") && other_client(view)
}

fn other_client(view: &View) -> bool {
    let model = model_of(view.file);
    OTHER_CLIENTS.iter().any(|name| model.dependency(name).is_some())
}
