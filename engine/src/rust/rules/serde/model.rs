//! The serde reading of a file, built once and shared by every serde rule that checks it: each
//! struct and enum with its merged attributes, its variants and fields with theirs, and the names
//! the file's `use` lines bring in. Rules ask it, never the attribute text, so a separate
//! `#[serde(default)]` line or a `cfg_attr` is read the same way by all of them.
use super::attrs::{Attributes, last};
use crate::rust::rules::support::View;
use crate::rust::tree::RustTree;
use std::cell::RefCell;
use std::rc::Rc;

/// A field: named (`id: u64`) or one element of a tuple (`(u64)`), whose name is then empty.
pub struct Field {
    pub node: u32,
    pub name: String,
    /// The type node.
    pub ty: u32,
    pub attributes: Attributes,
}

/// The fields of a struct or a variant.
pub enum Shape {
    Named(Vec<Field>),
    Tuple(Vec<Field>),
    Unit,
}

/// A variant of an enum.
pub struct Variant {
    pub node: u32,
    pub name: String,
    pub attributes: Attributes,
    pub shape: Shape,
}

/// What a struct or an enum holds.
pub enum Body {
    Struct(Shape),
    Enum(Vec<Variant>),
}

/// A struct or an enum of the file.
pub struct Container {
    pub node: u32,
    pub name: String,
    pub generic: bool,
    pub attributes: Attributes,
    pub body: Body,
}

/// Container attributes that hand reading to another type or another impl.
const HANDED: &[&str] = &["from", "try_from", "transparent"];

impl Container {
    /// Whether serde's derive reads this type from its own fields: it derives `Deserialize`, and
    /// neither `from`, `try_from` nor `transparent` hands reading to another type.
    pub fn reads_itself(&self) -> bool {
        let handed = HANDED.iter().any(|key| self.attributes.has(key));
        self.attributes.derives("Deserialize") && !handed
    }
}

/// The serde reading of one file.
pub struct Serde {
    pub containers: Vec<Container>,
    /// The name each `use` line brings in, with the path it stands for.
    imports: Vec<(String, String)>,
}

thread_local! {
    /// The tree the reading was built for last on this thread, with that reading.
    static LAST: RefCell<Option<(Rc<RustTree>, Rc<Serde>)>> = const { RefCell::new(None) };
}

impl Serde {
    /// The reading of the view's file, built by the first serde rule that checks the file and
    /// reused by the others, as the tree is.
    pub fn of(view: &View) -> Rc<Serde> {
        let tree = RustTree::shared(view.file);
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            let built = last.as_ref().filter(|(built, _)| Rc::ptr_eq(built, &tree));
            if let Some((_, serde)) = built {
                return serde.clone();
            }
            let serde = Rc::new(Serde::read(view));
            *last = Some((tree, serde.clone()));
            serde
        })
    }

    pub fn read(view: &View) -> Serde {
        let mut containers = Vec::new();
        let mut imports = Vec::new();
        for node in view.all() {
            match view.kind(node) {
                "struct_item" | "enum_item" => containers.push(container(view, node)),
                "use_declaration" => {
                    let Some(path) = view.field(node, "argument") else {
                        continue;
                    };
                    let text = without_comments(view.text(path)).replace(" as ", "@");
                    imports.extend(brought(&text.split_whitespace().collect::<String>()));
                }
                _ => {}
            }
        }
        Serde { containers, imports }
    }

    /// The one struct or enum of the file with this name; none when there are several.
    pub fn named(&self, name: &str) -> Option<&Container> {
        let mut found = self.containers.iter().filter(|container| container.name == name);
        found.next().filter(|_| found.next().is_none())
    }

    /// The full path a type path written in the file stands for, through its `use` lines:
    /// `serde_json::Value` for `Value` after `use serde_json::Value;`. A single name the file does
    /// not import, or imports twice, is unknown.
    pub fn full(&self, written: &str) -> Option<String> {
        let written = written.trim_start_matches("::");
        let (head, rest) = match written.split_once("::") {
            Some((head, rest)) => (head, Some(rest)),
            None => (written, None),
        };
        let mut found = self.imports.iter().filter(|(name, _)| name == head);
        match (found.next(), found.next(), rest) {
            (Some((_, path)), None, Some(rest)) => Some(format!("{path}::{rest}")),
            (Some((_, path)), None, None) => Some(path.clone()),
            (None, _, Some(_)) => Some(written.to_string()),
            _ => None,
        }
    }
}

/// The text of a `use` path without its comments, which may hold commas and braces of their own.
fn without_comments(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        let end = if rest[at..].starts_with("//") { "\n" } else { "*/" };
        kept.push_str(&rest[..at]);
        kept.push(' ');
        rest = rest[at + 2..].split_once(end).map_or("", |(_, after)| after);
    }
    kept + rest
}

/// The names one `use` path brings in, its spaces taken out and ` as ` written `@`: `a::{b, c@d, e::{f}}` brings
/// `b`, `d` and `f`. A glob brings nothing the reading can name.
fn brought(path: &str) -> Vec<(String, String)> {
    let Some((prefix, list)) = path.split_once('{') else {
        return one(path).into_iter().collect();
    };
    let list = list.strip_suffix('}').unwrap_or_default();
    parts(list)
        .into_iter()
        .flat_map(|part| brought(&format!("{prefix}{part}")))
        .collect()
}

/// The entries of a `use` list, split at the commas outside its nested lists.
fn parts(list: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let split = list.split(|letter: char| {
        match letter {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        letter == ',' && depth == 0
    });
    split.filter(|part| !part.is_empty()).collect()
}

fn one(path: &str) -> Option<(String, String)> {
    let (path, alias) = match path.split_once('@') {
        Some((path, alias)) => (path, alias),
        None => (path, last(path)),
    };
    let path = path.strip_suffix("::self").unwrap_or(path);
    let alias = if alias == "self" { last(path) } else { alias };
    (!path.ends_with('*')).then(|| (alias.to_string(), path.to_string()))
}

/// The path a type names without its type arguments, `std::option::Option` of
/// `std::option::Option<u8>`; none for a reference, a tuple, an array or another kind of type.
pub fn head<'f>(view: &View<'f>, ty: u32) -> Option<&'f str> {
    let path = if view.kind(ty) == "generic_type" {
        view.field(ty, "type")?
    } else {
        ty
    };
    let named = matches!(view.kind(path), "type_identifier" | "scoped_type_identifier");
    named.then(|| view.text(path))
}

/// Whether a type is written `Option<..>`, which serde's derive reads as `None` when the field is
/// missing.
pub fn is_option(view: &View, ty: u32) -> bool {
    view.kind(ty) == "generic_type" && head(view, ty).is_some_and(|path| last(path) == "Option")
}

fn name_of(view: &View, node: u32) -> String {
    view.field(node, "name")
        .map(|name| view.text(name))
        .unwrap_or_default()
        .to_string()
}

fn container(view: &View, node: u32) -> Container {
    let body = view.field(node, "body");
    let body = if view.kind(node) == "enum_item" {
        Body::Enum(body.map(|list| variants(view, list)).unwrap_or_default())
    } else {
        Body::Struct(shape(view, body))
    };
    Container {
        node,
        name: name_of(view, node),
        generic: view.field(node, "type_parameters").is_some(),
        attributes: Attributes::of(view, node),
        body,
    }
}

fn variants(view: &View, list: u32) -> Vec<Variant> {
    let nodes = view.children(list).iter().copied();
    let variant = |node: u32| Variant {
        node,
        name: name_of(view, node),
        attributes: Attributes::of(view, node),
        shape: shape(view, view.field(node, "body")),
    };
    nodes
        .filter(|node| view.kind(*node) == "enum_variant")
        .map(variant)
        .collect()
}

fn shape(view: &View, body: Option<u32>) -> Shape {
    let Some(body) = body else { return Shape::Unit };
    let field = |node: u32, name: String, ty: u32| Field {
        node,
        name,
        ty,
        attributes: Attributes::of(view, node),
    };
    let children = view.children(body).iter().copied();
    if view.kind(body) != "field_declaration_list" {
        let types = children.filter(|node| view.nodes[*node as usize].field == Some("type"));
        return Shape::Tuple(types.map(|ty| field(ty, String::new(), ty)).collect());
    }
    let named = children.filter(|node| view.kind(*node) == "field_declaration");
    let named = named.filter_map(|node| {
        let name = name_of(view, node).trim_start_matches("r#").to_string();
        Some(field(node, name, view.field(node, "type")?))
    });
    Shape::Named(named.collect())
}
