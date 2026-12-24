mod chosen;
pub mod reach;

use super::held;
use super::takes::{Take, awaited};
use crate::rust::bindings::{BodyKind, Hint, Typer};
use crate::rust::rules::crates::{model_of, resolved_type_name};
use crate::rust::rules::per_item::graph;
use crate::rust::rules::per_item::shape::deferred::in_package;
use crate::rust::rules::support::{View, attributes, callee, in_test, receiver};
use chosen::Choice;
use std::ops::Range;
use std::path::{Path, PathBuf};

const BROWSER: &[&str] = &["web_sys::", "js_sys::", "wasm_bindgen::"];

pub struct Call {
    pub target: String,
    pub name: String,
    pub awaited: bool,
    pub choice: Choice,
    pub at: usize,
    pub line: usize,
    pub column: usize,
}

impl Call {
    pub fn of(view: &View, call: u32, target: String, name: String) -> Call {
        let at = view.nodes[call as usize].start;
        let (line, column) = view.place(&view.file.text, at);
        Call { target, name, awaited: awaited(view, call), choice: Choice::of(view, call), at, line, column }
    }
}

pub struct Held {
    pub holder: String,
    pub method: String,
    pub live: Range<usize>,
    pub take: Take,
    pub takes: Vec<Take>,
    pub calls: Vec<Call>,
}

pub struct Method {
    pub id: String,
    pub asynchronous: bool,
    pub shared: bool,
    pub private: bool,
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
    pub one_thread: bool,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub held: Vec<Held>,
}

pub fn of(view: &View) -> Facts {
    let bindings = view.bindings();
    let typer = Typer::new(view);
    let package = in_package(view.file).0.unwrap_or(Path::new(&view.file.path));
    let one_thread = BROWSER.iter().any(|name| view.file.text.contains(name));
    let mut facts = Facts { package: package.into(), one_thread, held: held::of(view, &bindings), ..Facts::default() };
    for node in view.all() {
        match view.kind(node) {
            "struct_item" => facts.fields.extend(fields(view, &typer, node)),
            "function_item" if !in_test(view, node) => {
                let Some(id) = graph::declared(view, node) else { continue };
                let asynchronous = bindings.body(node + 1).is_some_and(|body| body.kind == BodyKind::AsyncFn);
                let (shared, private) = (shares_self(view, node), private(view, node));
                let mut method = Method { id, asynchronous, shared, private, takes: Vec::new(), calls: Vec::new() };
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

fn private(view: &View, method: u32) -> bool {
    let of_a_trait = view.parent(method).and_then(|list| view.parent(list)).and_then(|item| view.field(item, "trait"));
    let named = view.children(method).iter().any(|part| view.kind(*part) == "visibility_modifier");
    of_a_trait.is_none() && !named
}

fn shares_self(view: &View, method: u32) -> bool {
    let first = view.field(method, "parameters").and_then(|list| view.children(list).first().copied());
    let text = first.map(|receiver| view.text(receiver)).unwrap_or_default();
    let shared = text.contains('&') || text.contains("Arc<");
    shared && !text.split(|letter: char| !letter.is_alphanumeric()).any(|word| word == "mut")
}

pub fn enclosing(view: &View, node: u32) -> Option<u32> {
    let mut at = Some(node);
    while let Some(outer) = at {
        let inside_impl = view.kind(outer) == "function_item"
            && view.parent(outer).and_then(|list| view.parent(list)).is_some_and(|item| view.kind(item) == "impl_item");
        if inside_impl {
            return Some(outer);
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
