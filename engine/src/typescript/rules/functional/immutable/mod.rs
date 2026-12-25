//! eslint-plugin-functional 10.0.1 `prefer-immutable-types` (MIT) with the options the preset gives it:
//! `{ enforcement: "ReadonlyDeep", variables: { ignoreInFunctions: true } }`. Parameters, return types, variables
//! and class properties are rated by is-immutable-type 5.0.4 (BSD-3-Clause) on the compiler's answers; a class
//! property or parameter property without `readonly` gets the plugin's suggestion to add it. The type cache keeps
//! what the original keeps: answers by type node for the run, answers by type for one visited node, the identity
//! that nitpicker's plugin wrapper gives each type.
mod nodes;
mod shapes;
mod targets;
mod walk;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{object_flags, type_flags};
use shapes::{Data, NodeRef};
use std::collections::HashMap;

pub const RULE: &str = "functional/prefer-immutable-types";

pub const CALCULATING: f64 = f64::INFINITY;
pub const MUTABLE: f64 = 2.0;
pub const READONLY_SHALLOW: f64 = 3.0;
pub const READONLY_DEEP: f64 = 4.0;
pub const IMMUTABLE: f64 = 5.0;

const ENFORCEMENT: f64 = READONLY_DEEP;
const MAX_TYPE_ARGUMENT_DEPTH: usize = 12;

/// Answers by type node, kept for the run as is-immutable-type's global cache keeps them.
#[derive(Default)]
struct NodeAnswers(HashMap<NodeRef, f64>);

/// The cache of one visited node: by type node from the run, by type for this node alone.
pub struct Cache {
    nodes: NodeAnswers,
    types: HashMap<u64, f64>,
    deep: HashMap<u64, bool>,
    /// The node answers this file changed, with what they held before, undone when the file goes back.
    changed: Vec<(NodeRef, Option<f64>)>,
}

pub struct Walker<'t> {
    pub types: &'t mut Types,
    cache: &'t mut Cache,
    pub tasks: Vec<walk::Task>,
    pub stack: Vec<usize>,
    /// Whether overrides match the library's way, which also tries the symbol's name.
    pub library: bool,
    pub max: f64,
    /// How many tasks have finished with a value, so a check can tell whether the value it reads is its own.
    pub finished: u64,
}

fn is_reference(kind: &Type) -> bool {
    kind.flags & type_flags::OBJECT != 0 && kind.object_flags & object_flags::REFERENCE != 0
}

/// Whether type references nest under the type deeper than the plugin wrapper gives an identity of their own.
fn nests_too_deep(types: &mut Types, kind: &Type) -> bool {
    let mut level = vec![kind.clone()];
    for depth in 0..=MAX_TYPE_ARGUMENT_DEPTH {
        let references: Vec<Type> = level.into_iter().filter(is_reference).collect();
        if references.is_empty() {
            return false;
        }
        if depth == MAX_TYPE_ARGUMENT_DEPTH {
            return true;
        }
        level = references
            .iter()
            .flat_map(|reference| types.type_arguments(reference))
            .collect();
    }
    false
}

impl Walker<'_> {
    /// Such types share the compiler's recursion identity, which the server does not answer: the file goes back
    /// to the plugin rule.
    fn too_deep(&mut self, kind: &Type) -> bool {
        if let Some(known) = self.cache.deep.get(&kind.id) {
            return *known;
        }
        let deep = nests_too_deep(self.types, kind);
        self.cache.deep.insert(kind.id, deep);
        if deep {
            self.types
                .refuse("a type nests type arguments too deep for an identity of its own");
        }
        deep
    }

    /// `getCachedData`: by the type node when there is one, else by the type.
    pub fn cached(&mut self, data: &Data) -> Option<f64> {
        match &data.node {
            Some(node) => self.cache.nodes.0.get(node).copied(),
            None if self.too_deep(&data.kind) => None,
            None => self.cache.types.get(&data.kind.id).copied(),
        }
    }

    /// `cacheData`: under the type node when there is one, and under the type.
    pub fn keep(&mut self, data: &Data, immutability: f64) {
        if let Some(node) = &data.node {
            let before = self.cache.nodes.0.insert(node.clone(), immutability);
            self.cache.changed.push((node.clone(), before));
        }
        if !self.too_deep(&data.kind) {
            self.cache.types.insert(data.kind.id, immutability);
        }
    }
}

fn immutability_name(value: f64) -> &'static str {
    match value {
        value if value.is_nan() => "Unknown",
        MUTABLE => "Mutable",
        READONLY_SHALLOW => "ReadonlyShallow",
        READONLY_DEEP => "ReadonlyDeep",
        IMMUTABLE => "Immutable",
        _ => "Calculating",
    }
}

/// `getTypeImmutability` of a type node or a type, from a fresh task list.
fn rate(types: &mut Types, cache: &mut Cache, data: Data, library: bool) -> f64 {
    let mut walker = Walker {
        types,
        cache,
        tasks: Vec::new(),
        stack: Vec::new(),
        library,
        max: ENFORCEMENT,
        finished: 0,
    };
    walker.rate(data)
}

struct Found {
    start: u32,
    end: u32,
    message: String,
    fixes: Fixes,
}

fn below(what: &str, actual: f64, node: Node) -> Option<Found> {
    if actual >= ENFORCEMENT {
        return None;
    }
    let message = format!(
        "{what} should have an immutability of at least \"ReadonlyDeep\" (actual: \"{}\").",
        immutability_name(actual)
    );
    Some(Found {
        start: node.start(),
        end: node.end(),
        message,
        fixes: Fixes::default(),
    })
}

fn readonly_suggestion(node: Node, before: Node) -> Found {
    let fixes = Fixes::suggestion(
        "propertyModifierSuggestion",
        Some(Edit::insert(before.start(), "readonly ")),
    );
    Found {
        start: node.start(),
        end: node.end(),
        message: "Property should have a readonly modifier.".to_string(),
        fixes,
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    if !context.selected.contains(&RULE) {
        return;
    }
    let mut types = types.borrow_mut();
    let nodes = types.take_store::<NodeAnswers>();
    let mut cache = Cache {
        nodes,
        types: HashMap::new(),
        deep: HashMap::new(),
        changed: Vec::new(),
    };
    let mut found = Vec::new();
    for node in view.program().subtree() {
        cache.types.clear();
        targets::visit(&mut types, &mut cache, node, &mut found);
        if types.refused.is_some() {
            break;
        }
    }
    if types.refused.is_some() {
        for (node, before) in cache.changed.drain(..).rev() {
            match before {
                Some(value) => cache.nodes.0.insert(node, value),
                None => cache.nodes.0.remove(&node),
            };
        }
    }
    types.put_store(std::mem::take(&mut cache.nodes));
    drop(types);
    for Found {
        start,
        end,
        message,
        fixes,
    } in found
    {
        context.report_fixing(RULE, (start, Some(end)), message, &fixes);
    }
}
