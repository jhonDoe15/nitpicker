use super::{File, Kind, Scope, closure_home, is_test_code, lent};
use crate::rust::bindings::Binding;
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};
use std::collections::HashSet;

const PASSES: &[&str] = &[
    "unwrap",
    "expect",
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
    "ok",
];
const NAMES_A_CONNECTION: &[&str] = &[
    "Transaction",
    "Connection",
    "Executor",
    "Client",
    "Conn",
    "Tx",
    "Txn",
    "Trx",
];

pub struct Begun {
    pub scope: Scope,
    pub call: u32,
    pub is_async: bool,
    pub name: String,
}

fn started(view: &View, value: u32) -> Option<u32> {
    let mut at = value;
    let mut has_run = false;
    loop {
        at = match view.kind(at) {
            "try_expression" | "await_expression" => {
                has_run = true;
                *view.children(at).first()?
            }
            "parenthesized_expression" => *view.children(at).first()?,
            "match_expression" => {
                has_run = true;
                view.field(at, "value")?
            }
            "call_expression" if callee(view, at).is_some_and(|name| PASSES.contains(&name)) => {
                has_run = true;
                receiver(view, at)?
            }
            _ => break,
        };
    }
    let is_begin = view.kind(at) == "call_expression"
        && matches!(callee(view, at), Some("begin" | "transaction"))
        && receiver(view, at).is_some()
        && arguments(view, at).is_empty();
    (is_begin && has_run).then_some(at)
}

fn begin_of(view: &View, binding: &Binding) -> Option<u32> {
    let holder = binding.holder;
    match view.kind(holder) {
        "let_declaration" => started(view, view.field(holder, "value")?),
        "let_condition" => {
            let value = view.field(holder, "value")?;
            let is_good = view
                .field(holder, "pattern")
                .is_some_and(|pattern| view.text(pattern).starts_with("Ok("));
            is_good.then(|| started(view, value)).flatten()
        }
        "match_arm" => {
            let is_good = view
                .field(holder, "pattern")
                .is_some_and(|pattern| view.text(pattern).starts_with("Ok("));
            let matched = view.parent(view.parent(holder)?)?;
            let is_returned = view
                .field(holder, "value")
                .is_some_and(|value| view.text(value) == binding.name);
            (is_good && !is_returned)
                .then(|| started(view, view.field(matched, "value")?))
                .flatten()
        }
        _ => None,
    }
}

fn end_of(view: &View, holder: u32) -> Option<u32> {
    match view.kind(holder) {
        "let_condition" => {
            let mut at = holder;
            loop {
                at = view.parent(at)?;
                if matches!(view.kind(at), "if_expression" | "while_expression") {
                    return view.field(at, "consequence").or_else(|| view.field(at, "body"));
                }
            }
        }
        "match_arm" => view.field(holder, "value"),
        _ => view.parent(holder),
    }
}

pub fn named(file: &File) -> Vec<Begun> {
    let view = &file.view;
    let found = file.bindings.all().iter().filter_map(|binding| {
        let call = begin_of(view, binding).filter(|call| !is_test_code(view, *call))?;
        let home = file.bindings.body(binding.holder)?;
        let scope = Scope {
            kind: Kind::Named,
            end: end_of(view, binding.holder)?,
            home: home.node,
            names: HashSet::from([binding.node]),
        };
        Some(Begun {
            scope,
            call,
            is_async: home.is_async,
            name: binding.name.clone(),
        })
    });
    found.collect()
}

pub fn closures(file: &File) -> Vec<Begun> {
    let view = &file.view;
    let calls = view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && callee(view, *node) == Some("transaction"));
    let found = calls.filter(|call| !is_test_code(view, *call)).filter_map(|call| {
        receiver(view, call)?;
        let closure = *arguments(view, call)
            .iter()
            .find(|given| view.kind(**given) == "closure_expression")?;
        let list = view.field(closure, "parameters")?;
        let parameter = file.bindings.all().iter().find(|binding| {
            binding.holder == list
                || view.kind(binding.holder) == "parameter" && view.parent(binding.holder) == Some(list)
        })?;
        let (home, end) = closure_home(view, closure)?;
        let is_async = view.kind(home) == "async_block"
            || view.marks(closure).contains("async")
            || view.text(closure).starts_with("async");
        let scope = Scope {
            kind: Kind::Closure { begin: call },
            end,
            home,
            names: HashSet::from([parameter.node]),
        };
        Some(Begun {
            scope,
            call,
            is_async,
            name: parameter.name.clone(),
        })
    });
    found.collect()
}

pub struct Lendable {
    pub scope: Scope,
    pub function: u32,
    pub position: usize,
    pub count: usize,
}

fn may_hold_a_connection(view: &View, function: u32, ty: &str) -> bool {
    let bare = ty.trim_start_matches('&').trim_start_matches("mut ").trim();
    let generics = view
        .field(function, "type_parameters")
        .map_or("", |list| view.text(list));
    let is_generic = generics
        .split(|letter: char| !letter.is_alphanumeric())
        .any(|name| name == bare);
    is_generic
        || ty
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| NAMES_A_CONNECTION.iter().any(|name| word.ends_with(name)))
}

pub fn parameters(file: &File) -> Vec<Lendable> {
    let view = &file.view;
    let mut found = Vec::new();
    for function in view.all().filter(|node| view.kind(*node) == "function_item") {
        let (Some(list), Some(end)) = (view.field(function, "parameters"), view.field(function, "body")) else {
            continue;
        };
        let given: Vec<u32> = view
            .children(list)
            .iter()
            .copied()
            .filter(|one| view.kind(*one) == "parameter")
            .collect();
        for (position, parameter) in given.iter().enumerate() {
            let ty = view.field(*parameter, "type").map_or("", |ty| view.text(ty));
            let bound = file.bindings.all().iter().find(|binding| binding.holder == *parameter);
            let Some(binding) = bound.filter(|_| may_hold_a_connection(view, function, ty)) else {
                continue;
            };
            if is_test_code(view, function) {
                break;
            }
            let scope = Scope {
                kind: Kind::Parameter,
                end,
                home: function,
                names: HashSet::from([binding.node]),
            };
            found.push(Lendable {
                scope,
                function,
                position,
                count: given.len(),
            });
        }
    }
    found
}

pub fn begun_on(file: &File, call: u32) -> Option<u32> {
    let view = &file.view;
    let on = receiver(view, call)?;
    let read = view.below(on).find(|node| file.bindings.resolve(*node).is_some())?;
    (lent(view, read) == on || read == on)
        .then(|| file.bindings.resolve(read).map(|binding| binding.node))
        .flatten()
}

pub fn function_name(view: &View, node: u32) -> String {
    let name = outer_function(view, node).and_then(|function| view.field(function, "name"));
    name.map(|name| view.text(name).to_string()).unwrap_or_default()
}
