//! The collaborators that a struct of the file is given: a clock it holds behind a generic or `dyn` trait, and an
//! HTTP client that a constructor takes.
use crate::rust::rules::serde::model::Serde;
use crate::rust::rules::support::View;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Clock,
    Http,
}

pub struct Field<'f> {
    pub kind: Kind,
    pub name: &'f str,
}

pub struct Given<'f> {
    pub fields: Vec<Field<'f>>,
    pub impls: Vec<u32>,
}

pub fn has_self(view: &View, function: u32) -> bool {
    view.field(function, "parameters").is_some_and(|list| {
        view.children(list)
            .iter()
            .any(|part| view.kind(*part) == "self_parameter")
    })
}

/// The last name of a path, without its type arguments.
fn base(written: &str) -> &str {
    let path = written.split('<').next().unwrap_or_default().trim();
    path.rsplit("::").next().unwrap_or_default()
}

/// Trait names that stand for a source of the time of day. Other `..Clock` traits count ticks or monotonic time.
const CLOCKS: &[&str] = &["Clock", "WallClock", "UtcClock"];

/// Whether a bound says the value tells the time of day.
fn tells_time(imports: &Serde, bounds: &str) -> bool {
    let compact: String = bounds.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("Generator<DateTime")
        || compact.split('+').any(|bound| {
            let written = bound
                .strip_prefix("dyn")
                .or_else(|| bound.strip_prefix("impl"))
                .unwrap_or(bound);
            let full = imports.full(written).unwrap_or_else(|| written.to_string());
            CLOCKS.contains(&base(written)) && !full.starts_with("governor") && !full.starts_with("quanta")
        })
}

/// What the type parameters of an item are bound to, from its own parameter list and `where` clause.
fn bounds<'f>(view: &View<'f>, item: u32, found: &mut HashMap<&'f str, Vec<&'f str>>) {
    let headers = view
        .children(item)
        .iter()
        .filter(|node| matches!(view.kind(**node), "type_parameters" | "where_clause"));
    for node in headers.flat_map(|header| view.below(*header)) {
        let (name, bound) = match view.kind(node) {
            "where_predicate" => (view.field(node, "left"), view.field(node, "bounds")),
            "type_parameter" | "constrained_type_parameter" => (
                view.field(node, "name").or_else(|| view.field(node, "left")),
                view.field(node, "bounds"),
            ),
            _ => continue,
        };
        if let (Some(name), Some(bound)) = (name, bound) {
            found
                .entry(view.text(name))
                .or_default()
                .push(view.text(bound).trim_start_matches(':').trim());
        }
    }
}

/// The type inside `&`, `Arc<..>`, `Box<..>` and `Rc<..>`.
fn held(written: &str) -> &str {
    let mut at = written.trim();
    if let Some(borrowed) = at.strip_prefix('&') {
        at = borrowed.trim_start();
        if at.starts_with('\'') {
            at = at.split_once(' ').map_or(at, |(_, rest)| rest.trim_start());
        }
    }
    while let Some(inner) = ["Arc<", "Box<", "Rc<"]
        .iter()
        .find_map(|outer| at.strip_prefix(outer))
        .and_then(|rest| rest.strip_suffix('>'))
    {
        at = inner.trim();
    }
    at
}

fn is_http_client(imports: &Serde, written: &str) -> bool {
    imports
        .full(held(written))
        .is_some_and(|path| path == "reqwest::Client")
}

/// Whether a constructor takes an HTTP client: a function without `self` that returns the type.
fn takes_client(view: &View, imports: &Serde, name: &str, impls: &[u32]) -> bool {
    let takes = |node: u32| {
        let returns = view
            .field(node, "return_type")
            .map(|kind| view.text(kind))
            .unwrap_or_default();
        let makes_it = returns
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == "Self" || word == name);
        makes_it
            && !has_self(view, node)
            && view.field(node, "parameters").is_some_and(|list| {
                view.children(list).iter().any(|part| {
                    view.field(*part, "type")
                        .is_some_and(|kind| is_http_client(imports, view.text(kind)))
                })
            })
    };
    impls
        .iter()
        .flat_map(|block| view.below(*block))
        .any(|node| view.kind(node) == "function_item" && takes(node))
}

pub fn given<'f>(view: &View<'f>, imports: &Serde) -> Vec<Given<'f>> {
    let mut impls: HashMap<(Option<u32>, &str), Vec<u32>> = HashMap::new();
    for node in view.all().filter(|node| view.kind(*node) == "impl_item") {
        if let Some(kind) = view.field(node, "type") {
            impls
                .entry((view.parent(node), base(view.text(kind))))
                .or_default()
                .push(node);
        }
    }
    let mut found = Vec::new();
    for item in view.all().filter(|node| view.kind(*node) == "struct_item") {
        let (Some(name), Some(body)) = (view.field(item, "name"), view.field(item, "body")) else {
            continue;
        };
        let Some(own) = impls.get(&(view.parent(item), view.text(name))) else {
            continue;
        };
        let mut generics = HashMap::new();
        for node in std::iter::once(item).chain(own.iter().copied()) {
            bounds(view, node, &mut generics);
        }
        let mut fields = Vec::new();
        for field in view
            .children(body)
            .iter()
            .copied()
            .filter(|node| view.kind(*node) == "field_declaration")
        {
            let (Some(own_name), Some(kind)) = (view.field(field, "name"), view.field(field, "type")) else {
                continue;
            };
            let written = held(view.text(kind));
            let clock = match generics.get(written) {
                Some(bounds) => bounds.iter().any(|bound| tells_time(imports, bound)),
                None => (written.starts_with("dyn ") || written.starts_with("impl ")) && tells_time(imports, written),
            };
            if clock {
                fields.push(Field {
                    kind: Kind::Clock,
                    name: view.text(own_name),
                });
            } else if is_http_client(imports, view.text(kind)) && takes_client(view, imports, view.text(name), own) {
                fields.push(Field {
                    kind: Kind::Http,
                    name: view.text(own_name),
                });
            }
        }
        if !fields.is_empty() {
            found.push(Given {
                fields,
                impls: own.clone(),
            });
        }
    }
    found
}
