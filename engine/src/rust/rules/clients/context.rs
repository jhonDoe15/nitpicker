use super::idle::waits_between;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::graph::{Namesakes, declared};
use crate::rust::rules::per_item::shape::exits::jump_after;
use crate::rust::rules::per_item::shape::{fixed, per_element};
use crate::rust::rules::serde::model::Serde;
use crate::rust::rules::support::{View, arguments, attributes, callee, calls, receiver};
use crate::rust::rules::wiring::fields::{self, Kind};

const CONSTRUCTORS: &[&str] = &["main", "new", "default", "build", "init", "setup", "connect"];
const PREFIXES: &[&str] = &["new_", "with_", "from_", "init_", "build_", "connect_"];
const ROUTES: &[&str] = &[
    "get",
    "post",
    "put",
    "delete",
    "patch",
    "head",
    "options",
    "trace",
    "any",
    "on",
    "to",
    "fallback",
    "default_service",
];
const ROUTERS: &[&str] = &["axum::routing::", "axum::Router::", "actix_web::"];
const VERBS: &[&str] = &["get", "post", "put", "delete", "patch", "head", "options", "route"];
const COMMANDS: &[&str] = &["Args", "Parser", "Subcommand", "StructOpt"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Loop,
    Item,
}

pub fn repeated(view: &View, node: u32) -> Option<Repeat> {
    let mut at = node;
    let mut left = None;
    while let Some(outer) = view.parent(at) {
        left = left.or_else(|| jump_after(view, at));
        match view.kind(outer) {
            "function_item" => return None,
            "while_expression" | "loop_expression" | "for_expression" => match left {
                Some("return_expression") => return None,
                Some(_) => left = None,
                None if turns(view, outer, at) => return Some(Repeat::Loop),
                None => {}
            },
            "closure_expression" => {
                let call = view.parent(outer).and_then(|list| view.parent(list));
                if call.is_some_and(|call| per_element(view, call, outer) || streams(view, call)) {
                    return Some(Repeat::Item);
                }
            }
            _ => {}
        }
        at = outer;
    }
    None
}

fn turns(view: &View, around: u32, from: u32) -> bool {
    if view.kind(around) == "for_expression" {
        let over = view.field(around, "value");
        return view.nodes[from as usize].field == Some("body") && over.is_some_and(|over| !fixed(view, over));
    }
    !awaits_an_answer(view, around) && !waits_between(view, around)
}

fn awaits_an_answer(view: &View, around: u32) -> bool {
    let sleeps = calls(view, around)
        .into_iter()
        .any(|call| callee(view, call) == Some("sleep"));
    let condition = view
        .field(around, "condition")
        .map_or("", |condition| view.text(condition));
    let limited = ["elapsed", "deadline", "Instant::now"]
        .iter()
        .any(|word| condition.contains(word));
    let answered = view
        .below(around)
        .filter(|node| view.kind(*node) == "if_expression")
        .any(|branch| {
            let asked = view
                .field(branch, "condition")
                .map_or("", |condition| view.text(condition));
            let success = ["is_ok", "Ok(", "is_success"].iter().any(|word| asked.contains(word));
            let done = |node: u32| matches!(view.kind(node), "return_expression" | "break_expression");
            success
                && view
                    .field(branch, "consequence")
                    .is_some_and(|body| view.below(body).any(done))
        });
    sleeps && (limited || answered)
}

fn streams(view: &View, call: u32) -> bool {
    let each = matches!(
        callee(view, call),
        Some("map" | "for_each" | "then" | "for_each_concurrent")
    );
    each && receiver(view, call).is_some_and(|on| view.text(on).contains("stream::iter(") && !fixed(view, on))
}

pub fn holder_of<'f>(view: &View<'f>, function: u32) -> &'f str {
    let holder = view.parent(function).and_then(|list| view.parent(list));
    let written = holder.and_then(|holder| view.field(holder, "type"));
    written
        .and_then(|written| view.text(written).split('<').next())
        .unwrap_or_default()
}

fn command_types(view: &View) -> Vec<String> {
    view.all()
        .filter(|item| matches!(view.kind(*item), "struct_item" | "enum_item"))
        .filter(|item| {
            attributes(view, *item)
                .iter()
                .any(|one| COMMANDS.iter().any(|word| one.contains(word)))
        })
        .filter_map(|item| view.field(item, "name").map(|name| view.text(name).to_string()))
        .collect()
}

pub struct Known<'f> {
    pub commands: Vec<String>,
    pub namesakes: Namesakes<'f>,
    given_a_client: Vec<u32>,
}

impl<'f> Known<'f> {
    pub fn of(view: &View<'f>) -> Known<'f> {
        let imports = Serde::of(view);
        let given = fields::given(view, &imports)
            .into_iter()
            .filter(|given| given.fields.iter().any(|field| field.kind == Kind::Http))
            .flat_map(|given| given.impls)
            .collect();
        Known {
            commands: command_types(view),
            namesakes: Namesakes::of(view),
            given_a_client: given,
        }
    }
}

fn command(view: &View, known: &Known, function: u32) -> bool {
    let parameters = view.field(function, "parameters").map_or("", |list| view.text(list));
    let name = holder_of(view, function);
    parameters.contains("ArgMatches") || known.commands.iter().any(|command| command == name)
}

fn given_a_client(view: &View, known: &Known, function: u32) -> bool {
    let holder = view.parent(function).and_then(|list| view.parent(list));
    holder.is_some_and(|holder| known.given_a_client.contains(&holder))
}

pub fn name_of<'f>(view: &View<'f>, function: u32) -> &'f str {
    view.field(function, "name").map_or("", |name| view.text(name))
}

pub fn set_up(view: &View, known: &Known, function: u32) -> bool {
    let name = name_of(view, function);
    CONSTRUCTORS.contains(&name)
        || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        || command(view, known, function)
}

pub fn borrows_self(view: &View, function: u32) -> bool {
    let parameters = view.field(function, "parameters").map(|list| view.children(list));
    parameters
        .into_iter()
        .flatten()
        .any(|part| view.kind(*part) == "self_parameter" && view.text(*part).starts_with('&'))
}

pub fn gives_up_self(view: &View, function: u32) -> bool {
    let parameters = view
        .field(function, "parameters")
        .map(|list| view.children(list))
        .unwrap_or_default();
    let own = parameters.iter().find(|part| view.kind(**part) == "self_parameter");
    own.is_some_and(|own| !view.text(*own).contains('&'))
}

pub fn serving_method(view: &View, known: &Known, function: u32) -> bool {
    borrows_self(view, function) && !set_up(view, known, function) && !given_a_client(view, known, function)
}

pub fn keys(view: &View, known: &Known, function: u32) -> Vec<String> {
    declared(view, function)
        .into_iter()
        .chain(known.namesakes.in_file(view, function))
        .collect()
}

pub fn actix_handler(view: &View, function: u32) -> bool {
    attributes(view, function).iter().any(|attribute| {
        let inner = attribute.trim_start_matches("#[").trim_start_matches("actix_web::");
        let verb = inner.split('(').next().unwrap_or_default();
        VERBS.contains(&verb) && inner.contains("(\"") || attribute.contains("debug_handler")
    })
}

fn routes(view: &View, call: u32) -> bool {
    if !callee(view, call).is_some_and(|name| ROUTES.contains(&name)) {
        return false;
    }
    let mut root = call;
    while let Some(inner) = receiver(view, root) {
        root = inner;
    }
    resolved(view, root).is_some_and(|path| ROUTERS.iter().any(|router| path.starts_with(router)))
}

pub fn given_to_a_route(view: &View, node: u32) -> bool {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|_| view.kind(at) != "function_item") {
        let call = view.parent(outer).filter(|_| view.kind(outer) == "arguments");
        if view.kind(at) == "closure_expression" && call.is_some_and(|call| routes(view, call)) {
            return true;
        }
        at = outer;
    }
    false
}

pub fn registered(view: &View, known: &Known, call: u32) -> Vec<String> {
    if !routes(view, call) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for given in arguments(view, call) {
        if !matches!(view.kind(given), "identifier" | "scoped_identifier") {
            continue;
        }
        found.extend(resolved(view, given));
        let name = view.text(given);
        found.extend(
            known
                .namesakes
                .first(name)
                .and_then(|function| known.namesakes.in_file(view, function)),
        );
    }
    found
}
