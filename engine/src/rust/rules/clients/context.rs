use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::graph::{declared, in_file};
use crate::rust::rules::per_item::shape::{fixed, per_element};
use crate::rust::rules::serde::model::Serde;
use crate::rust::rules::support::{View, arguments, attributes, callee, receiver};
use crate::rust::rules::wiring::fields::{self, Kind};

const CONSTRUCTORS: &[&str] = &["main", "new", "default", "build", "init", "setup", "connect"];
const PREFIXES: &[&str] = &["new_", "with_", "from_", "init_", "build_", "connect_"];
const ROUTES: &[&str] = &["get", "post", "put", "delete", "patch", "head", "options", "trace", "any", "on", "to"];
const VERBS: &[&str] = &["get", "post", "put", "delete", "patch", "head", "options", "route"];
const COMMANDS: &[&str] = &["Args", "Parser", "Subcommand"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Loop,
    Item,
}

pub fn repeated(view: &View, node: u32) -> Option<Repeat> {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "function_item" => return None,
            "while_expression" | "loop_expression" => return Some(Repeat::Loop),
            "for_expression" if view.nodes[at as usize].field == Some("body") => {
                if view.field(outer, "value").is_some_and(|over| !fixed(view, over)) {
                    return Some(Repeat::Loop);
                }
            }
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

fn streams(view: &View, call: u32) -> bool {
    let each = matches!(callee(view, call), Some("map" | "for_each" | "then" | "for_each_concurrent"));
    each && receiver(view, call).is_some_and(|on| view.text(on).contains("stream::iter(") && !fixed(view, on))
}

fn command(view: &View, function: u32) -> bool {
    let holder = view.parent(function).and_then(|list| view.parent(list));
    let Some(written) = holder.and_then(|holder| view.field(holder, "type")) else { return false };
    let name = view.text(written).split('<').next().unwrap_or_default();
    view.all().any(|item| {
        matches!(view.kind(item), "struct_item" | "enum_item")
            && view.field(item, "name").is_some_and(|found| view.text(found) == name)
            && attributes(view, item).iter().any(|one| COMMANDS.iter().any(|word| one.contains(word)))
    })
}

fn given_a_client(view: &View, function: u32) -> bool {
    let holder = view.parent(function).and_then(|list| view.parent(list));
    let imports = Serde::of(view);
    fields::given(view, &imports).iter().any(|given| {
        given.fields.iter().any(|field| field.kind == Kind::Http)
            && holder.is_some_and(|holder| given.impls.contains(&holder))
    })
}

pub fn name_of<'f>(view: &View<'f>, function: u32) -> &'f str {
    view.field(function, "name").map_or("", |name| view.text(name))
}

pub fn set_up(view: &View, function: u32) -> bool {
    let name = name_of(view, function);
    CONSTRUCTORS.contains(&name) || PREFIXES.iter().any(|prefix| name.starts_with(prefix)) || command(view, function)
}

pub fn borrows_self(view: &View, function: u32) -> bool {
    let parameters = view.field(function, "parameters").map(|list| view.children(list));
    parameters
        .into_iter()
        .flatten()
        .any(|part| view.kind(*part) == "self_parameter" && view.text(*part).starts_with('&'))
}

pub fn serving_method(view: &View, function: u32) -> bool {
    borrows_self(view, function) && !set_up(view, function) && !given_a_client(view, function)
}

pub fn keys(view: &View, function: u32) -> Vec<String> {
    declared(view, function).into_iter().chain(in_file(view, function)).collect()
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
    resolved(view, root).is_some_and(|path| path.starts_with("axum::routing::") || path.starts_with("actix_web::"))
}

pub fn registered(view: &View, call: u32) -> Vec<String> {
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
        let here = view.all().find(|node| view.kind(*node) == "function_item" && name_of(view, *node) == name);
        found.extend(here.and_then(|function| in_file(view, function)));
    }
    found
}
