mod chosen;
pub mod reach;

use super::held;
use super::takes::{Take, awaited};
use crate::rust::bindings::{BodyKind, Hint, Typer};
use crate::rust::rules::crates::{model_of, resolved_type_name};
use crate::rust::rules::per_item::graph;
use crate::rust::rules::per_item::shape::deferred::package_root;
use crate::rust::rules::support::{View, attributes, callee, in_test, receiver};
use chosen::Choice;
use std::path::{Path, PathBuf};

pub struct Call {
    pub target: String,
    pub name: String,
    pub awaited: bool,
    pub choice: Choice,
    pub line: usize,
    pub column: usize,
}

impl Call {
    pub fn of(view: &View, call: u32, target: String, name: String) -> Call {
        let (line, column) = view.place(&view.file.text, view.nodes[call as usize].start);
        Call { target, name, awaited: awaited(view, call), choice: Choice::of(view, call), line, column }
    }
}

pub struct Held {
    pub holder: String,
    pub take: Take,
    pub takes: Vec<Take>,
    pub calls: Vec<Call>,
}

pub struct Method {
    pub id: String,
    pub asynchronous: bool,
    pub takes: Vec<(Take, Choice)>,
    pub calls: Vec<Call>,
}

pub struct Field {
    pub owner: String,
    pub name: String,
    pub written: String,
}

#[derive(Default)]
pub struct Facts {
    pub package: PathBuf,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub held: Vec<Held>,
}

pub fn of(view: &View) -> Facts {
    let bindings = view.bindings();
    let typer = Typer::new(view);
    let path = Path::new(&view.file.path);
    let package = package_root(path).unwrap_or(path);
    let mut facts = Facts { package: package.into(), held: held::of(view, &bindings), ..Facts::default() };
    for node in view.all() {
        match view.kind(node) {
            "struct_item" => facts.fields.extend(fields(view, &typer, node)),
            "function_item" if !in_test(view, node) => {
                let Some(id) = graph::declared(view, node) else { continue };
                let asynchronous = bindings.body(node + 1).is_some_and(|body| body.kind == BodyKind::AsyncFn);
                let mut method = Method { id, asynchronous, takes: Vec::new(), calls: Vec::new() };
                let own = |inner: u32| bindings.body(inner).is_some_and(|body| body.node == node);
                for call in view.below(node).filter(|inner| view.kind(*inner) == "call_expression" && own(*inner)) {
                    let (take, on_self) = (Take::of(view, call), called(view, call));
                    if take.is_none() && on_self.is_none() || switched_off(view, call) {
                        continue;
                    }
                    let choice = Choice::of(view, call);
                    if choice.callers {
                        continue;
                    }
                    method.calls.extend(on_self.map(|(target, name)| Call::of(view, call, target, name)));
                    method.takes.extend(take.map(|take| (take, choice)));
                }
                facts.methods.push(method);
            }
            _ => {}
        }
    }
    facts
}

pub fn holder(view: &View, node: u32) -> Option<String> {
    let mut at = Some(node);
    while let Some(outer) = at {
        let inside_impl = view.kind(outer) == "function_item"
            && view.parent(outer).and_then(|list| view.parent(list)).is_some_and(|item| view.kind(item) == "impl_item");
        if inside_impl {
            return graph::declared(view, outer)?.rsplit_once("::").map(|(holder, _)| holder.to_string());
        }
        at = view.parent(outer);
    }
    None
}

pub fn called(view: &View, call: u32) -> Option<(String, String)> {
    receiver(view, call).filter(|on| view.kind(*on) == "self")?;
    Some((graph::called(view, call)?, callee(view, call)?.to_string()))
}

pub fn switched_off(view: &View, node: u32) -> bool {
    let mut at = Some(node);
    while let Some(inner) = at.filter(|inner| view.kind(*inner) != "function_item") {
        if attributes(view, inner).iter().any(|attribute| attribute.contains("cfg(")) {
            return true;
        }
        at = view.parent(inner);
    }
    false
}

fn fields(view: &View, typer: &Typer, item: u32) -> Vec<Field> {
    let Some((name, body)) = view.field(item, "name").zip(view.field(item, "body")) else { return Vec::new() };
    let Some(owner) = resolved_type_name(view, &model_of(view.file), name) else { return Vec::new() };
    let field = |name: String, ty: u32| match typer.written(ty) {
        Hint::Written(written) => Some(Field { owner: owner.clone(), name, written }),
        _ => None,
    };
    let members = view.children(body).iter().copied();
    if view.kind(body) == "field_declaration_list" {
        let named = members.filter_map(|member| view.field(member, "name").zip(view.field(member, "type")));
        return named.filter_map(|(name, ty)| field(view.text(name).to_string(), ty)).collect();
    }
    let types = members.filter(|member| view.nodes[*member as usize].field == Some("type"));
    types.enumerate().filter_map(|(at, ty)| field(at.to_string(), ty)).collect()
}
