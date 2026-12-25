use super::Lower;
use super::expressions::MUTATING;
use crate::context::state::facts::Open;
use crate::engine::source::{SourceFile, parent, walk};
use crate::java::helpers::{annotation_names, has_modifier};
use crate::java::types::index::TypeIndex;
use crate::java::types::scope::FileScope;
use tree_sitter::Node;

const INERT_ON_FIELD: &[&str] = &[
    "Nullable",
    "NonNull",
    "Nonnull",
    "SuppressWarnings",
    "Deprecated",
    "GuardedBy",
    "VisibleForTesting",
];
const INERT_ON_TYPE: &[&str] = &[
    "Service",
    "Component",
    "Repository",
    "Controller",
    "RestController",
    "Configuration",
    "Deprecated",
    "SuppressWarnings",
    "FunctionalInterface",
    "Slf4j",
    "Order",
    "Primary",
    "Profile",
    "Transactional",
];
pub(super) const REFLECTION: &[&str] = &[
    "getDeclaredField",
    "getDeclaredFields",
    "VarHandle",
    "FieldUpdater",
    "MethodHandles",
    "setAccessible",
];
const PRIMITIVES: &[&str] = &["boolean", "byte", "short", "char", "int", "long", "float", "double"];
const IMMUTABLE: &[(&str, &str)] = &[
    ("java.lang", "Boolean"),
    ("java.lang", "Byte"),
    ("java.lang", "Short"),
    ("java.lang", "Character"),
    ("java.lang", "Integer"),
    ("java.lang", "Long"),
    ("java.lang", "Float"),
    ("java.lang", "Double"),
    ("java.lang", "String"),
    ("java.math", "BigDecimal"),
    ("java.math", "BigInteger"),
    ("java.time", "Instant"),
    ("java.time", "LocalDate"),
    ("java.time", "LocalDateTime"),
    ("java.time", "Duration"),
    ("java.util", "UUID"),
];

fn only(file: &SourceFile, declaration: Node, allowed: &[&str]) -> bool {
    annotation_names(file, declaration)
        .iter()
        .all(|name| allowed.contains(&name.rsplit('.').next().unwrap_or(name)))
}

fn serialized(file: &SourceFile, declaration: Node) -> bool {
    ["interfaces", "superclass"]
        .iter()
        .filter_map(|clause| declaration.child_by_field_name(clause))
        .any(|clause| {
            let text = &file.text[clause.byte_range()];
            ["Serializable", "Externalizable", "Exception", "Error"]
                .iter()
                .any(|name| text.contains(name))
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

pub fn declared(file: &SourceFile, declaration: Node, field: Node, project: bool) -> Option<Open> {
    if !project && !has_modifier(field, "private") {
        Some(Open::Visible)
    } else if !only(file, field, INERT_ON_FIELD) || annotated(file, declaration) {
        Some(Open::Annotated)
    } else if serialized(file, declaration) && !has_modifier(field, "transient") && !has_modifier(field, "static") {
        Some(Open::Serialized)
    } else {
        REFLECTION
            .iter()
            .any(|name| file.text.contains(name))
            .then_some(Open::Reflective)
    }
}

pub(super) struct Names<'s> {
    pub scope: &'s FileScope,
    pub project: Option<&'s TypeIndex>,
}

impl Names<'_> {
    pub fn immutable(&self, declared: &str) -> bool {
        if PRIMITIVES.contains(&declared) {
            return true;
        }
        if let Some((package, name)) = declared.rsplit_once('.') {
            return IMMUTABLE.contains(&(package, name));
        }
        let Some((package, name)) = IMMUTABLE.iter().find(|(_, name)| *name == declared) else {
            return false;
        };
        if self.declared_here(name) {
            return false;
        }
        if let Some(imported) = self.scope.single.get(*name) {
            return *imported == format!("{package}.{name}");
        }
        !self.shadowed(name) && (*package == "java.lang" || self.scope.on_demand.iter().any(|one| one == package))
    }

    fn declared_here(&self, name: &str) -> bool {
        self.scope
            .names
            .values()
            .any(|full| full.rsplit('.').next() == Some(name))
    }

    fn shadowed(&self, name: &str) -> bool {
        let neighbour = match self.scope.package.as_str() {
            "" => name.to_string(),
            package => format!("{package}.{name}"),
        };
        let inherited = |index: &TypeIndex| {
            let mut ancestors = self.scope.names.values().flat_map(|own| index.lineage(own).to_vec());
            ancestors.any(|ancestor| index.has(&format!("{ancestor}.{name}")))
        };
        self.scope.static_single.contains_key(name)
            || self
                .project
                .is_some_and(|index| index.has(&neighbour) || inherited(index))
    }
}

pub(super) fn written(file: &SourceFile, node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    let is = |field: &str| holder.child_by_field_name(field) == Some(node);
    match holder.kind() {
        "assignment_expression" => is("left"),
        "update_expression" => true,
        "field_access" if is("object") => written(file, holder),
        "array_access" if is("array") => written(file, holder),
        "parenthesized_expression" | "cast_expression" => written(file, holder),
        "method_invocation" if is("object") => {
            let name = holder
                .child_by_field_name("name")
                .map_or("", |it| &file.text[it.byte_range()]);
            MUTATING.contains(&name)
        }
        _ => false,
    }
}

pub(super) fn unaccounted(lower: &Lower, owner: Node) -> Vec<String> {
    let mut top = owner;
    while let Some(holder) = parent(top).filter(|holder| holder.kind() != "program") {
        top = holder;
    }
    let mut found = Vec::new();
    walk(top, |node| {
        let name = match node.kind() {
            "field_access" => node.child_by_field_name("field"),
            "identifier" => Some(node).filter(|_| {
                parent(node).is_none_or(|holder| holder.kind() != "field_access")
                    || parent(node).and_then(|holder| holder.child_by_field_name("object")) == Some(node)
            }),
            _ => None,
        };
        let Some(name) = name.map(|it| &lower.file.text[it.byte_range()]) else {
            return;
        };
        if lower.fields.contains(name) && !lower.accounted.contains(&node.id()) && written(lower.file, node) {
            found.push(name.to_string());
        }
    });
    found
}
