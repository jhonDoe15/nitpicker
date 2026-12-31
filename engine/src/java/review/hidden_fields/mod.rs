//! `HiddenInheritedField`: a name declared in a class that hides a field it inherits and also uses.
mod declared;
mod parameters;
mod regions;
mod uses;

use super::source::{At, Source};
use super::types::{Field, Index, Kind, Type};
use super::{Main, Row, row};
use rayon::prelude::*;
use regions::{Method, Regions};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::json;

/// A field that a class inherits, and the class that declares it.
struct Inherited<'t, 'a> {
    field: &'t Field<'a>,
    owner: &'t Type<'a>,
}

/// The first place where each inherited name is declared in a method or in the rest of the body, and the inherited
/// names that are read before that.
struct Scope<'r, 'a> {
    method: Option<&'r Method<'r, 'a>>,
    declared: FxHashMap<&'a str, At>,
    used: FxHashSet<&'a str>,
}

struct Hiding<'a> {
    index: At,
    kind: &'static str,
    scope: &'a str,
}

fn is_visible(field: &Field, owner: &Type, below: &[&Type]) -> bool {
    if field.has("static") || field.has("private") {
        return false;
    }
    field.has("public") || field.has("protected") || below.iter().all(|each| each.package() == owner.package())
}

fn inherited<'t, 'a>(index: &Index<'t, 'a>, of: usize) -> Vec<Inherited<'t, 'a>> {
    let chain: Vec<&Type> = index.class_chain(of).into_iter().map(|at| &index.types[at]).collect();
    let mut seen: FxHashSet<&str> = FxHashSet::default();
    let mut found = Vec::new();
    for (at, owner) in chain.iter().enumerate().skip(1) {
        let fresh = owner.fields.iter().filter(|field| seen.insert(field.name));
        found.extend(
            fresh
                .filter(|field| is_visible(field, owner, &chain[..at]))
                .map(|field| Inherited { field, owner }),
        );
    }
    found
}

/// The names read as `this.name` or `super.name`.
fn read_on<'a>(source: &Source<'a>, own: &[At], owner: &str) -> FxHashSet<&'a str> {
    own.iter()
        .filter_map(|index| parameters::member_on(source, *index, owner))
        .collect()
}

fn scope_of<'r, 'a>(
    source: &Source<'a>,
    names: &FxHashSet<&str>,
    indexes: &[At],
    place: (Option<&'r Method<'r, 'a>>, Option<At>),
) -> Scope<'r, 'a> {
    let (method, class_open) = place;
    let mut declared = FxHashMap::default();
    let mut used = FxHashSet::default();
    for index in indexes.iter().copied() {
        let name = source.text(index);
        if !names.contains(name) || declared.contains_key(name) {
            continue;
        }
        if class_open != Some(source.opener(index)) && declared::declares_at(source, index) {
            declared.insert(name, index);
        } else if uses::is_short_use(source, index) {
            used.insert(name);
        }
    }
    Scope { method, declared, used }
}

fn hiding<'a>(source: &Source<'a>, scope: &Scope<'_, 'a>, name: &str) -> Option<Hiding<'a>> {
    let method = scope.method?;
    let index = *scope.declared.get(name)?;
    let is_parameter = index < method.frame.body.from;
    if is_parameter && parameters::is_expected(source, method, name) {
        return None;
    }
    Some(Hiding {
        index,
        kind: if is_parameter { "parameter" } else { "variable" },
        scope: method.frame.name,
    })
}

fn class_rows(main: &Main, class: &Type, inherited: &[Inherited]) -> Vec<Row> {
    let source = &main.source;
    let shown = |found: &Hiding, parent: &Inherited| {
        let data = json!({
            "name": parent.field.name,
            "kind": found.kind,
            "owner": parent.owner.name,
            "type": class.name,
            "scope": found.scope,
        });
        row(main.display, source.line(found.index), data)
    };
    let regions = Regions::of(source, class);
    let body = regions.own(class.body);
    let (on_this, on_super) = (read_on(source, &body, "this"), read_on(source, &body, "super"));
    let mut rows: Vec<Row> = class
        .fields
        .iter()
        .filter(|field| !field.has("static") && on_super.contains(field.name))
        .filter_map(|field| {
            let parent = inherited.iter().find(|parent| parent.field.name == field.name)?;
            let found = Hiding {
                index: field.index,
                kind: "field",
                scope: class.name,
            };
            Some(shown(&found, parent))
        })
        .collect();
    let left: Vec<&Inherited> = inherited
        .iter()
        .filter(|parent| class.fields.iter().all(|field| field.name != parent.field.name))
        .collect();
    let names: FxHashSet<&str> = left.iter().map(|parent| parent.field.name).collect();
    let instance = regions.methods.iter().filter(|method| !method.is_static);
    let mut scopes: Vec<Scope> = instance
        .map(|method| scope_of(source, &names, &regions.own(method.span()), (Some(method), None)))
        .collect();
    let outside = regions.outside_methods(&body);
    scopes.push(scope_of(source, &names, &outside, (None, Some(class.body.from - 1))));
    for parent in left {
        let name = parent.field.name;
        let is_used =
            on_this.contains(name) || on_super.contains(name) || scopes.iter().any(|scope| scope.used.contains(name));
        if is_used {
            let found = scopes.iter().filter_map(|scope| hiding(source, scope, name));
            rows.extend(found.map(|found| shown(&found, parent)));
        }
    }
    rows
}

pub fn rows(main: &[Main], index: &Index) -> Vec<Row> {
    index
        .types
        .par_iter()
        .enumerate()
        .filter(|(_, class)| class.kind == Kind::Class && class.has_superclass())
        .flat_map_iter(|(at, class)| {
            let inherited = inherited(index, at);
            if inherited.is_empty() {
                Vec::new()
            } else {
                class_rows(&main[class.file.main], class, &inherited)
            }
        })
        .collect()
}
