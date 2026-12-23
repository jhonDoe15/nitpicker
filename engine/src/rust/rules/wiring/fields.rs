//! The collaborators that a struct of the file is given: a clock it holds behind a generic or `dyn` trait, and an
//! HTTP client that a constructor takes.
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

/// Whether a `use` line of the file brings `name` in from `from`.
pub fn imports(view: &View, from: &str, name: &str) -> bool {
    view.all().filter(|node| view.kind(*node) == "use_declaration").any(|node| {
        let text = view.text(node);
        let path = text.split_once("use ").map(|(_, path)| path).unwrap_or_default().trim_start_matches("::");
        path.starts_with(from)
            && path[from.len()..].starts_with("::")
            && path.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name)
    })
}

/// The last name of a path, without its type arguments.
fn base(written: &str) -> &str {
    let path = written.split('<').next().unwrap_or_default().trim();
    path.rsplit("::").next().unwrap_or_default()
}

/// Whether a bound says the value tells the time of day.
fn tells_time(bounds: &str) -> bool {
    let compact: String = bounds.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("Generator<DateTime")
        || compact.split('+').any(|bound| base(bound.trim_start_matches("dyn").trim_start_matches("impl")).ends_with("Clock") && !bound.contains("quanta"))
}

/// What the type parameters of an item are bound to, from the parameter list and the `where` clause.
fn bounds<'f>(view: &View<'f>, item: u32, found: &mut HashMap<&'f str, Vec<&'f str>>) {
    for node in view.below(item) {
        let (name, bound) = match view.kind(node) {
            "where_predicate" => (view.field(node, "left"), view.field(node, "bounds")),
            "type_parameter" | "constrained_type_parameter" => (view.field(node, "name").or_else(|| view.field(node, "left")), view.field(node, "bounds")),
            _ => continue,
        };
        if let (Some(name), Some(bound)) = (name, bound) {
            found.entry(view.text(name)).or_default().push(view.text(bound).trim_start_matches(':').trim());
        }
    }
}

/// The type inside `&`, `Arc<..>`, `Box<..>` and `Rc<..>`.
fn held(written: &str) -> &str {
    let mut at = written.trim().trim_start_matches('&').trim();
    while let Some(inner) = ["Arc<", "Box<", "Rc<"].iter().find_map(|outer| at.strip_prefix(outer)).and_then(|rest| rest.strip_suffix('>')) {
        at = inner.trim();
    }
    at
}

fn is_http_client(view: &View, written: &str) -> bool {
    let inner = held(written);
    inner == "reqwest::Client" || inner == "Client" && imports(view, "reqwest", "Client")
}

/// Whether an associated function without `self` takes an HTTP client: the type is built from one.
fn takes_client(view: &View, impls: &[u32]) -> bool {
    impls.iter().flat_map(|block| view.below(*block)).any(|node| {
        view.kind(node) == "function_item"
            && view.field(node, "parameters").is_some_and(|list| {
                let parts = view.children(list);
                !parts.iter().any(|part| view.kind(*part) == "self_parameter")
                    && parts.iter().any(|part| view.field(*part, "type").is_some_and(|kind| is_http_client(view, view.text(kind))))
            })
    })
}

pub fn given<'f>(view: &View<'f>) -> Vec<Given<'f>> {
    let impls: Vec<u32> = view.all().filter(|node| view.kind(*node) == "impl_item").collect();
    let mut found = Vec::new();
    for item in view.all().filter(|node| view.kind(*node) == "struct_item") {
        let (Some(name), Some(body)) = (view.field(item, "name"), view.field(item, "body")) else { continue };
        let own: Vec<u32> = impls
            .iter()
            .copied()
            .filter(|block| view.field(*block, "type").is_some_and(|kind| base(view.text(kind)) == view.text(name)))
            .collect();
        if own.is_empty() {
            continue;
        }
        let mut generics = HashMap::new();
        for node in std::iter::once(item).chain(own.iter().copied()) {
            bounds(view, node, &mut generics);
        }
        let mut fields = Vec::new();
        for field in view.children(body).iter().copied().filter(|node| view.kind(*node) == "field_declaration") {
            let (Some(name), Some(kind)) = (view.field(field, "name"), view.field(field, "type")) else { continue };
            let written = held(view.text(kind));
            let clock = match generics.get(written) {
                Some(bounds) => bounds.iter().any(|bound| tells_time(bound)),
                None => (written.starts_with("dyn ") || written.starts_with("impl ")) && tells_time(written),
            };
            if clock {
                fields.push(Field { kind: Kind::Clock, name: view.text(name) });
            } else if is_http_client(view, view.text(kind)) && takes_client(view, &own) {
                fields.push(Field { kind: Kind::Http, name: view.text(name) });
            }
        }
        if !fields.is_empty() {
            found.push(Given { fields, impls: own });
        }
    }
    found
}
