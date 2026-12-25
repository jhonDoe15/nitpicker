//! Error Prone checks that crash on code Lombok writes into a file. A run turns a crashed check off and compiles the
//! source set again, so the check reports nothing anywhere in that source set; a run on the engine sends such a file to
//! Error Prone with the check, which crashes the same way, and drops the engine's findings of the check for the set.
use super::Context;
use super::lombok_nonnull::{guarded_parameters, writes_canonical};
use super::lombok_rewrites::{named, non_null};
use crate::engine::source::Up;
use crate::engine::source::{named_children, walk};
use crate::java::helpers::modifiers;
use tree_sitter::Node;

/// `AnnotationPosition` reads the tokens between the modifiers and the type of a local Lombok's `val` declares; with
/// no modifiers written that range ends before it starts and Error Prone throws.
const ANNOTATION_POSITION: &str = "AnnotationPosition";
/// `StringConcatToTextBlock` takes the tokens of the message literal of a null check Lombok writes for `@NonNull`, which
/// has none, and throws. It looks at literals only where text blocks exist (Java 15).
const TEXT_BLOCK: &str = "StringConcatToTextBlock";
const TEXT_BLOCKS_FROM: u32 = 15;
/// `UnnecessarilyFullyQualified` casts the name of a `@lombok.Builder` written in full, which Lombok's builder code
/// copies as a plain name, and throws.
const FULLY_QUALIFIED: &str = "UnnecessarilyFullyQualified";
/// `AssertionFailureIgnored` builds its fix for a `fail()` that ends a `@SneakyThrows` body from the positions of the
/// `catch` Lombok writes at the annotation, which come before the call, and throws.
const ASSERTION_FAILURE: &str = "AssertionFailureIgnored";

/// The checks Error Prone crashes on in this file, in a source set with Lombok on the processor path.
pub fn crashes(context: &Context, root: Node) -> Vec<&'static str> {
    if !context.resolver.index.lombok {
        return Vec::new();
    }
    let mut found = Vec::new();
    let text_blocks = context.resolver.index.source_level >= TEXT_BLOCKS_FROM;
    let unsuppressed = super::lombok_config::suppresses_warnings(&context.file.path) == Some(false);
    let mut crash = |check: &'static str, at: Node| {
        if !context.suppressed(check, at) {
            found.push(check);
        }
    };
    walk(root, |node| match node.kind() {
        "local_variable_declaration" | "enhanced_for_statement" | "resource" if bare_val(context, node) => {
            crash(ANNOTATION_POSITION, node)
        }
        "marker_annotation" | "annotation" if qualified_builder(context, node) => crash(FULLY_QUALIFIED, node),
        "method_invocation" if super::assertion_failures::sneaky_fail_crashes(context, node) => {
            crash(ASSERTION_FAILURE, node)
        }
        "method_declaration" | "constructor_declaration"
            if text_blocks && !guarded_parameters(context, node).is_empty() =>
        {
            crash(TEXT_BLOCK, node)
        }
        "record_declaration"
            if text_blocks && (unsuppressed || writes_canonical(node)) && non_null_component(context, node) =>
        {
            crash(TEXT_BLOCK, node)
        }
        "field_declaration" if text_blocks && unsuppressed && non_null(context, node) => {
            if let Some(class) = node.up() {
                crash(TEXT_BLOCK, class);
            }
        }
        _ => {}
    });
    found.sort_unstable();
    found.dedup();
    found
}

/// A local whose type is Lombok's `val`, written without a modifier or annotation.
fn bare_val(context: &Context, node: Node) -> bool {
    let Some(written) = node.child_by_field_name("type") else {
        return false;
    };
    context.resolver.lombok_name(context.text(written), "val")
        && modifiers(node).is_none_or(|list| list.child_count() == 0)
}

/// `@lombok.Builder` written with its package.
fn qualified_builder(context: &Context, annotation: Node) -> bool {
    let written = annotation
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    written.contains('.') && named(context, annotation, &["lombok.Builder"])
}

fn non_null_component(context: &Context, record: Node) -> bool {
    let components = record
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    components.into_iter().any(|component| non_null(context, component))
}
