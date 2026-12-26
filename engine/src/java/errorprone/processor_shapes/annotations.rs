//! The annotations a declaration writes against those javac kept on it.
use super::super::processor_audit::body_members;
use super::super::processor_values::names_match;
use crate::engine::source::{SourceFile, named_children};
use crate::java::helpers::{annotation_names, class_body};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Type, flag, target};
use tree_sitter::Node;

/// Annotations the grammar leaves outside a method's modifiers: those written after its type parameters.
pub fn header_annotations(file: &SourceFile, declaration: Node, name: &str) -> Vec<String> {
    let text = |node: Node, field: &str| node.child_by_field_name(field).map(|found| file.text_of(found));
    body_members(declaration)
        .into_iter()
        .filter(|member| member.kind() == "method_declaration" && text(*member, "name") == Some(name))
        .flat_map(named_children)
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
        .filter_map(|part| text(part, "name").map(String::from))
        .collect()
}

/// The annotations written on an enum constant, which the type index does not keep.
pub fn constant_annotations(file: &SourceFile, declaration: Node, name: &str) -> Vec<String> {
    let Some(body) = class_body(declaration) else {
        return Vec::new();
    };
    let constant = named_children(body).into_iter().find(|part| {
        part.kind() == "enum_constant"
            && part
                .child_by_field_name("name")
                .is_some_and(|found| file.text_of(found) == name)
    });
    constant.map_or_default(|node| annotation_names(file, node).into_iter().map(String::from).collect())
}

/// Whether an annotation type holds an array of annotations that `is_held` accepts, as the container of repeated ones.
fn contains(container: &ClassInfo, is_held: impl Fn(&Type) -> bool) -> bool {
    container
        .methods
        .iter()
        .any(|method| method.name == "value" && matches!(&method.returns, Type::Array(element) if is_held(element)))
}

/// The first annotation the source writes that javac would have kept and did not: only annotation types the index knows
/// (from class files or source), whose retention and targets it reads, and that may sit where they are written. A
/// type annotation counts as kept in `kept` too.
pub fn dropped(written: &[String], kept: &[String], index: &TypeIndex, target: &str) -> Option<String> {
    let kept: Vec<String> = kept.iter().map(|name| name.replace('$', ".")).collect();
    let places = target::bit(target) | target::bit("TYPE_USE");
    let is_kept = |name: &String| {
        kept.iter().any(|found| {
            let holds = |element: &Type| element.name().replace('$', ".") == *name;
            found == name || index.get(found).is_some_and(|holder| contains(holder, holds))
        })
    };
    let is_dropped = |name: &&String| {
        let Some(info) = index.get(name) else { return false };
        // Retention is the type's own `@Retention`, from its class file or its source; none means the class file keeps it.
        let known = info.flags & flag::ANNOTATION != 0 && info.flags & flag::SOURCE_RETENTION == 0;
        let allowed = info.targets.is_none_or(|bits| bits & places != 0);
        known && allowed && !is_kept(name)
    };
    written.iter().find(is_dropped).cloned()
}

/// The first annotation javac kept that the source does not write. Each written annotation accounts for one kept one,
/// so an added annotation of another package with the same simple name is not hidden by it. A repeated annotation
/// comes back as its container only when the source writes it less than twice.
pub fn unkept(written: &[String], kept: &[String], index: &TypeIndex) -> Option<String> {
    let mut left: Vec<&String> = written.iter().collect();
    let repeated = |element: &Type| {
        let same = written.iter().filter(|written| names_match(written, &element.name()));
        same.count() >= 2
    };
    let container = |name: &str| index.get(name).is_some_and(|info| contains(info, repeated));
    for name in kept.iter().map(|name| name.replace('$', ".")) {
        let at = left
            .iter()
            .position(|written| **written == name)
            .or_else(|| left.iter().position(|written| names_match(written, &name)));
        match at {
            Some(at) => {
                left.remove(at);
            }
            None if container(&name) => {}
            None => return Some(name),
        }
    }
    None
}
