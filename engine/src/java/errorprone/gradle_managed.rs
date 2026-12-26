//! Types Gradle instantiates itself: it subclasses them, so injected getters are abstract and constructors are
//! injected by a generated subclass.
use super::Context;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const GRADLE: &str = "org.gradle.";

/// The declaration sits in a class that extends or implements a type of the Gradle API.
pub(super) fn in_gradle_managed_type(context: &Context, declaration: Node) -> bool {
    let Some(owner) = enclosing_type(context.file, context.resolver.scope, declaration) else {
        return false;
    };
    context
        .resolver
        .index
        .lineage(&owner)
        .iter()
        .any(|ancestor| *ancestor != owner && ancestor.starts_with(GRADLE))
}
