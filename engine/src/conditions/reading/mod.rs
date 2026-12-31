//! What a unit's tree says before any flow is followed: its values' types, models and widths, and the tests of the
//! helpers it calls in place of the calls.
pub mod builtins;
pub mod equality;
pub mod models;
pub mod predicates;
pub mod types;

use super::node::{Text, Tree};
use super::unit::{Language, Shared, Unit};
use super::widths;
use rustc_hash::FxHashSet;
use types::{Resolver, Types, declared_types};

pub struct Scope<'u> {
    pub types: Types,
    pub getters: Option<&'u FxHashSet<Text>>,
    pub owner: Option<&'u str>,
    pub language: Language,
    pub resolver: Option<Resolver<'u>>,
}

impl Scope<'_> {
    /// The declared type of a node's value read as a name.
    pub fn type_of(&self, node: &Tree) -> Option<&Text> {
        self.types.get(node.value.as_ref()?)
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

/// The word a label opens with and what follows its dot.
pub fn owner_of(name: &str) -> Option<(&str, &str)> {
    let (owner, rest) = name.split_once('.')?;
    (!owner.is_empty() && owner.bytes().all(is_word)).then_some((owner, rest))
}

pub fn modelled(unit: &Unit, shared: &Shared) -> Tree {
    let kotlin = unit.language == Language::Kotlin;
    let scope = Scope {
        types: declared_types(&unit.tree),
        getters: shared.getters.get(unit.file.as_str()),
        owner: owner_of(&unit.name).map(|(owner, _)| owner),
        language: unit.language,
        resolver: unit.imports.as_ref().map(|imports| Resolver {
            imports,
            classes: &shared.classes,
            kotlin,
        }),
    };
    let tree = models::modelled(&predicates::with_predicates(unit, &shared.helpers), &scope);
    match unit.language {
        Language::Python => tree,
        Language::Go => widths::go::typed(&tree, &scope.types),
        _ => widths::jvm::typed(&tree, &scope.types, kotlin),
    }
}
