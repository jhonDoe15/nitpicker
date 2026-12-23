use crate::context::state::facts::Open;
use crate::engine::source::{SourceFile, parent};
use crate::java::helpers::{annotation_names, has_modifier};
use tree_sitter::Node;

const INERT_ON_FIELD: &[&str] =
    &["Nullable", "NonNull", "Nonnull", "SuppressWarnings", "Deprecated", "GuardedBy", "VisibleForTesting"];
const INERT_ON_TYPE: &[&str] = &[
    "Service", "Component", "Repository", "Controller", "RestController", "Configuration", "Deprecated",
    "SuppressWarnings", "FunctionalInterface", "Slf4j", "Order", "Primary", "Profile", "Transactional",
];
const REFLECTION: &[&str] =
    &["getDeclaredField", "getDeclaredFields", "VarHandle", "FieldUpdater", "MethodHandles", "setAccessible"];
const IMMUTABLE: &[&str] = &[
    "boolean", "byte", "short", "char", "int", "long", "float", "double", "Boolean", "Byte", "Short", "Character",
    "Integer", "Long", "Float", "Double", "String", "BigDecimal", "BigInteger", "Instant", "LocalDate",
    "LocalDateTime", "Duration", "UUID",
];

fn only(file: &SourceFile, declaration: Node, allowed: &[&str]) -> bool {
    annotation_names(file, declaration)
        .iter()
        .all(|name| allowed.contains(&name.rsplit('.').next().unwrap_or(name)))
}

fn serialized(file: &SourceFile, declaration: Node) -> bool {
    ["interfaces", "superclass"].iter().filter_map(|clause| declaration.child_by_field_name(clause)).any(|clause| {
        let text = &file.text[clause.byte_range()];
        ["Serializable", "Externalizable", "Exception", "Error"].iter().any(|name| text.contains(name))
    })
}

fn annotated(file: &SourceFile, declaration: Node) -> bool {
    let mut current = Some(declaration);
    while let Some(node) = current {
        if node.kind().ends_with("_declaration") && !only(file, node, INERT_ON_TYPE) {
            return true;
        }
        current = parent(node);
    }
    false
}

pub fn declared(file: &SourceFile, declaration: Node, field: Node) -> Option<Open> {
    if !has_modifier(field, "private") {
        Some(Open::Visible)
    } else if !only(file, field, INERT_ON_FIELD) || annotated(file, declaration) {
        Some(Open::Annotated)
    } else if serialized(file, declaration) && !has_modifier(field, "transient") && !has_modifier(field, "static") {
        Some(Open::Serialized)
    } else {
        REFLECTION.iter().any(|name| file.text.contains(name)).then_some(Open::Reflective)
    }
}

pub fn immutable(declared: &str) -> bool {
    IMMUTABLE.contains(&declared.rsplit('.').next().unwrap_or(declared))
}
