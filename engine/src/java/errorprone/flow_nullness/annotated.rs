//! Where a source file's annotations can reach Error Prone's inference of a generic result. One on a declaration
//! of a class type speaks for that declaration and is read with it, by the checks of each expression. Any other
//! place, such as a type argument, a type variable, a supertype or a generic method's result, puts the file in doubt.
use super::super::Context;
use crate::engine::source::parent;
use crate::java::types::scope::type_parameter;
use std::sync::PoisonError;
use tree_sitter::Node;

/// A source class whose file may give a type variable or a type argument a nullness (`annotates_types`).
pub(super) fn annotated_bounds(context: &Context, class: &str) -> bool {
    static SEEN: std::sync::Mutex<Option<std::collections::HashMap<String, bool>>> = std::sync::Mutex::new(None);
    let Some(path) = context.project.sources.get(class) else {
        return true;
    };
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = seen.get_or_insert_with(Default::default);
    if let Some(found) = known.get(path) {
        return *found;
    }
    let found = if *path == context.file.path {
        own_annotations(context)
    } else {
        annotates_types(path)
    };
    known.insert(path.clone(), found);
    found
}

/// Whether an annotation sits on a declaration of a class type, where it speaks for that declaration alone.
fn plain_declaration(file: &crate::engine::source::SourceFile, annotation: Node) -> bool {
    let Some(declaration) = parent(annotation)
        .filter(|around| around.kind() == "modifiers")
        .and_then(parent)
    else {
        return false;
    };
    let written = declaration.child_by_field_name("type");
    declaration.child_by_field_name("type_parameters").is_none()
        && written.is_some_and(|written| {
            matches!(
                written.kind(),
                "type_identifier" | "scoped_type_identifier" | "generic_type"
            ) && type_parameter(file, declaration, file.text_of(written)).is_none()
        })
}

fn annotated_in(file: &crate::engine::source::SourceFile) -> bool {
    let root = file.tree.root_node();
    let mut found = root.has_error() || file.text.contains("DefaultNotNull");
    crate::engine::source::walk(root, |node| {
        found |= matches!(node.kind(), "annotation" | "marker_annotation")
            && annotated_text(file.text_of(node))
            && !plain_declaration(file, node);
    });
    found
}

/// Whether another file may give a type variable or a type argument a nullness; one that cannot be read may.
fn annotates_types(path: &str) -> bool {
    crate::engine::runner::parse(&path.into(), &crate::java::Java)
        .is_none_or(|file| annotated_text(&file.text) && annotated_in(&file))
}

/// The same for the file being checked, asked of its tree once.
pub(super) fn own_annotations(context: &Context) -> bool {
    *context
        .nullness
        .annotated_bounds
        .get_or_init(|| annotated_text(&context.file.text) && annotated_in(context.file))
}

/// Whether the text writes an annotation Error Prone counts for nullness, by its simple name, or `DefaultNotNull`.
pub(super) fn annotated_text(text: &str) -> bool {
    text.split('@').skip(1).any(|after| {
        let name: String = after
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
            .collect();
        let simple = name.rsplit('.').next().unwrap_or_default();
        crate::java::types::typemarks::nullness_relevant(simple)
            || simple == "DefaultNotNull"
            || simple.contains("Nullness")
            || simple.starts_with("Proto")
    })
}
