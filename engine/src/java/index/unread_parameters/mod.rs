use super::query::{Answer, View};
use super::summary::{Kind, Member, Role, Symbol, Type};
use super::unused_methods::candidates::{has_harmless_annotations, is_open_to_judgement, may_override};
use super::unused_methods::place::Places;
use super::unused_methods::signature::Signature;
use super::unused_methods::uses::handed_on;
use bodies::{Bodies, Body};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod bodies;

const RULE: &str = "coupling/unread-parameter";
const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;
const SYNTHETIC: u32 = 0x1000;
const LEFT_ALONE: [&str; 2] = ["unused", "ignore"];

struct Unread<'a> {
    owner: &'a Type,
    signature: Signature<'a>,
    parameters: Vec<usize>,
    written: Vec<Symbol>,
    implementations: usize,
}

pub fn unread_parameters(view: &View) -> Vec<Value> {
    if !view.whole() {
        return Vec::new();
    }
    let handed = handed_on(view);
    let lambdas = lambdas(view);
    let mut bodies = Bodies::default();
    let mut places: HashMap<PathBuf, Option<Places>> = HashMap::new();
    let mut rows = Vec::new();
    for owner in view.index.modules.values().flat_map(|module| &module.types) {
        let Some(source) = owner.source.as_deref().filter(|_| owner.role == Role::Main) else {
            continue;
        };
        let mut found: Vec<Unread> = owner
            .members
            .iter()
            .filter_map(|member| unread(view, &mut bodies, owner, member))
            .collect();
        if found.is_empty() || !is_open_to_judgement(view, owner, &handed) || made_by_a_lambda(view, &lambdas, owner) {
            continue;
        }
        found
            .iter_mut()
            .for_each(|unread| drop_named(view, &mut places, unread));
        let place = places
            .entry(source.to_path_buf())
            .or_insert_with(|| Places::read(source));
        rows.extend(
            place
                .iter()
                .flat_map(|place| found.iter().flat_map(|unread| shown(view, place, unread, source))),
        );
    }
    rows.sort_by_cached_key(Value::to_string);
    rows
}

fn unread<'a>(view: &View<'a>, bodies: &mut Bodies, owner: &'a Type, member: &'a Member) -> Option<Unread<'a>> {
    let names = &view.index.names;
    let signature = Signature::read(names.text(member.name)).filter(|signature| !signature.parameters.is_empty())?;
    let Answer::Known(overriders) = view.overriders(member.name) else {
        return None;
    };
    if member.access & (PRIVATE | STATIC | SYNTHETIC) != 0
        || overriders.is_empty()
        || !view.overridden(member.name).is_empty()
        || view.published(member.name) != Answer::Known(false)
        || view.named(member.name)
        || !overriders.iter().all(|method| {
            has_harmless_annotations(view, *method) && overrides_only(view, *method, member.name, &overriders)
        })
        || may_override(view, owner, signature.name)
    {
        return None;
    }
    let (mut written, mut implementations) = (Vec::new(), 0);
    let mut parameters: Vec<usize> = (0..signature.parameters.len()).collect();
    for method in std::iter::once(member.name).chain(overriders) {
        if let Body::Written { fixed, placeholder } = bodies.of(view, method)? {
            written.push(method);
            implementations += usize::from(!placeholder);
            parameters.retain(|parameter| !fixed[*parameter]);
        }
    }
    let is_unread = implementations > 0 && !parameters.is_empty();
    is_unread.then_some(Unread {
        owner,
        signature,
        parameters,
        written,
        implementations,
    })
}

/// Another interface with the same method needs the parameter too.
fn overrides_only(view: &View, method: Symbol, top: Symbol, below: &[Symbol]) -> bool {
    view.overridden(method)
        .iter()
        .all(|above| *above == top || below.contains(above))
}

fn drop_named(view: &View, places: &mut HashMap<PathBuf, Option<Places>>, unread: &mut Unread) {
    for method in &unread.written {
        let Some(owner) = view.type_around(*method) else {
            continue;
        };
        let Some(source) = owner.source.as_deref() else {
            continue;
        };
        let Some(signature) = Signature::read(view.index.names.text(*method)) else {
            continue;
        };
        let place = places
            .entry(source.to_path_buf())
            .or_insert_with(|| Places::read(source));
        let Some(place) = place else { continue };
        let owner = view.index.names.text(owner.name);
        unread
            .parameters
            .retain(|parameter| !place.may_read(owner, &signature, *parameter));
    }
}

fn lambdas(view: &View) -> HashSet<Symbol> {
    let references = view.index.modules.values().flat_map(|module| &module.references);
    references
        .filter(|reference| reference.kind == Kind::Lambda)
        .map(|reference| reference.target)
        .collect()
}

fn made_by_a_lambda(view: &View, lambdas: &HashSet<Symbol>, owner: &Type) -> bool {
    let Answer::Known(family) = view.subtypes(owner.name) else {
        return true;
    };
    std::iter::once(&owner.name)
        .chain(&family)
        .any(|name| lambdas.contains(name))
}

fn shown(view: &View, places: &Places, unread: &Unread, source: &Path) -> Vec<Value> {
    let owner = view.index.names.text(unread.owner.name);
    let Some(inputs) = places.inputs(owner, &unread.signature) else {
        return Vec::new();
    };
    let named = unread
        .parameters
        .iter()
        .filter_map(|parameter| inputs.get(*parameter))
        .filter(|input| {
            let name = input.name.to_lowercase();
            !input.is_annotated && !LEFT_ALONE.iter().any(|start| name.starts_with(start))
        });
    let row = |input: &super::unused_methods::place::Input| {
        json!({
            "rule": RULE,
            "source": source,
            "line": input.line,
            "symbol": format!("{}#{}:{}", owner.replace('/', "."), unread.signature.shown(), input.name),
            "values": {
                "method": unread.signature.name,
                "parameter": input.name,
                "implementations": unread.implementations.to_string(),
            },
        })
    };
    named.map(row).collect()
}
