//! The categories javac prints with any `-Xlint` list because they are on by default: `dep-ann` (from Java 9) for a
//! declaration with a `@deprecated` Javadoc tag and no `@Deprecated`, `strictfp` (from Java 17) for the modifier, and
//! `synchronization` (`identity` from javac 25) for a `synchronized` block on a value of a value-based class (one the
//! platform marks `jdk.internal.ValueBased`, which the class files and release signatures of 16 and later keep).
use super::Lint;
use crate::engine::source::{children, named_children};
use crate::java::errorprone::nodes::class_position;
use crate::java::fields::Fields;
use crate::java::types::deprecation::{annotated, tagged};
use crate::java::types::model::Type;
use crate::java::types::project::jdk_major;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

pub const DEP_ANN: &str = "dep-ann";
pub const STRICTFP: &str = "strictfp";
pub const SYNCHRONIZATION: &str = "synchronization";
pub const IDENTITY: &str = "identity";
const IDENTITY_FROM: u32 = 25;
const VALUE_BASED: &str = "jdk.internal.ValueBased";
/// The name the JDK's release signatures (`lib/ct.sym`) give the mark.
const VALUE_BASED_SIGNATURE: &str = "jdk.internal.ValueBased+Annotation";
const MEMBERS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "annotation_type_element_declaration",
];
const FIELDS: &[&str] = &["field_declaration", "constant_declaration"];

pub fn check(lint: &Lint) {
    let level = lint.index.source_level;
    let mut nodes = Vec::new();
    crate::engine::source::walk(lint.file.tree.root_node(), |node| nodes.push(node));
    for node in nodes {
        if level >= 9 {
            dep_ann(lint, node);
        }
        if level >= 17 && strictfp(lint, node) {
            lint.report(position_line(node), STRICTFP, "as of release 17, all floating-point expressions are evaluated strictly and 'strictfp' is not required".to_string());
        }
        if node.kind() == "synchronized_statement" {
            synchronization(lint, node);
        }
        if node.kind() == "package_declaration" {
            package_annotations(lint, node);
        }
    }
}

/// javac checks the annotations of a package for `@Deprecated`, which has no effect there, and for deprecated types,
/// elements and constants, all at the line of the first annotation. An annotation without arguments whose type is known
/// and, with the classes around it, not deprecated gives none of these; any other leaves the file to javac.
fn package_annotations(lint: &Lint, package: Node) {
    for annotation in children(package)
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
    {
        if !quiet_annotation(lint, annotation) {
            lint.hand_back(
                super::uses::BOTH,
                annotation,
                "an annotation of a package that javac may warn about",
            );
        }
    }
}

fn quiet_annotation(lint: &Lint, annotation: Node) -> bool {
    let Some(name) = annotation
        .field("name")
        .filter(|_| annotation.field("arguments").is_none())
    else {
        return false;
    };
    let written: String = lint.file.text_of(name).split_whitespace().collect();
    let class = lint
        .resolver
        .class_name(name, &written)
        .and_then(|class| lint.index.get(&class));
    let quiet = |name: &str| {
        lint.index
            .get(name)
            .is_none_or(|info| super::status(info.flags, &info.class_annotations).is_none())
    };
    class.is_some_and(|info| super::outward(&info.name).all(quiet) && info.name != "java.lang.Deprecated")
}

/// The line javac gives a declaration: the keyword of a type, the name of a member.
fn position_line(declaration: Node) -> usize {
    let at = if TYPE_DECLARATIONS.contains(&declaration.kind()) {
        class_position(declaration)
    } else {
        declaration
            .child_by_field_name("name")
            .map_or(declaration.start_byte(), |name| name.start_byte())
    };
    declaration
        .descendant_for_byte_range(at, at)
        .map_or(declaration.start_position().row, |found| found.start_position().row)
        + 1
}

fn dep_ann(lint: &Lint, node: Node) {
    let kind = node.kind();
    let declaration = TYPE_DECLARATIONS.contains(&kind)
        || MEMBERS.contains(&kind)
        || FIELDS.contains(&kind)
        || kind == "enum_constant";
    if !declaration || !tagged(lint.file, node) || annotated(lint.file, node) {
        return;
    }
    let message = || "deprecated item is not annotated with @Deprecated".to_string();
    if FIELDS.contains(&kind) {
        for declarator in children(node)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
        {
            let line = declarator
                .child_by_field_name("name")
                .unwrap_or(declarator)
                .start_position()
                .row
                + 1;
            lint.report(line, DEP_ANN, message());
        }
    } else {
        lint.report(position_line(node), DEP_ANN, message());
    }
}

fn strictfp(lint: &Lint, node: Node) -> bool {
    if !(TYPE_DECLARATIONS.contains(&node.kind())
        || matches!(node.kind(), "method_declaration" | "constructor_declaration"))
    {
        return false;
    }
    let modifiers = children(node).into_iter().find(|part| part.kind() == "modifiers");
    modifiers.is_some_and(|modifiers| {
        children(modifiers)
            .iter()
            .any(|part| lint.file.text_of(*part) == "strictfp")
    })
}

/// The category javac reports a lock on a value-based class under: `identity` from javac 25.
pub fn lock_category() -> &'static str {
    if jdk_major() >= IDENTITY_FROM {
        IDENTITY
    } else {
        SYNCHRONIZATION
    }
}

fn value_based(annotation: &str) -> bool {
    annotation == VALUE_BASED || annotation == VALUE_BASED_SIGNATURE
}

fn synchronization(lint: &Lint, statement: Node) {
    let Some(lock) = named_children(statement)
        .into_iter()
        .find(|part| part.kind() == "parenthesized_expression")
    else {
        return;
    };
    let resolver = lint.resolver.printing();
    match resolver.type_of(lock) {
        Some(Type::Class(name, _)) if lint.index.get(&name).is_some() => {
            if lint
                .index
                .get(&name)
                .is_some_and(|info| info.class_annotations.iter().any(|annotation| value_based(annotation)))
            {
                lint.report(
                    Lint::line(lock),
                    lock_category(),
                    "attempt to synchronize on an instance of a value-based class".to_string(),
                );
            }
        }
        Some(Type::Variable(_) | Type::Array(_)) => {}
        _ => lint.hand_back(&[lock_category()], lock, "a lock whose class the engine does not know"),
    }
}
