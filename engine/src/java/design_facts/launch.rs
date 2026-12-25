//! Whether a method named `main` can start a program.
use super::{parts, raw_type, segments};
use crate::engine::source::{SourceFile, children};
use tree_sitter::Node;

/// `Surface.launchable`: the parameters of a `main` that starts a program, none or one `String[]`.
pub(super) fn launchable(file: &SourceFile, parameters: &[Node]) -> bool {
    match parameters {
        [] => true,
        [only] => is_string_array(file, *only),
        _ => false,
    }
}

fn brackets(dimensions: Option<Node>) -> usize {
    dimensions.map_or(0, |written| {
        children(written).iter().filter(|part| part.kind() == "[").count()
    })
}

fn is_string_array(file: &SourceFile, parameter: Node) -> bool {
    let spread = parameter.kind() == "spread_parameter";
    let outside = ["modifiers", "variable_declarator", "annotation", "marker_annotation"];
    let written = parts(parameter)
        .into_iter()
        .find(|part| !outside.contains(&part.kind()));
    let declarator = if spread {
        parts(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
    } else {
        Some(parameter)
    };
    let named = declarator.and_then(|declarator| declarator.child_by_field_name("dimensions"));
    let Some(mut element) = written.map(raw_type) else {
        return false;
    };
    let mut dimensions = usize::from(spread) + brackets(named);
    while element.kind() == "array_type" {
        dimensions += brackets(element.child_by_field_name("dimensions"));
        let Some(inner) = element.child_by_field_name("element") else {
            return false;
        };
        element = raw_type(inner);
    }
    let names = segments(file, element).unwrap_or_default();
    let simple = names
        .iter()
        .position(|name| !name.starts_with(char::is_lowercase))
        .map(|from| &names[from..]);
    dimensions == 1 && simple.is_some_and(|simple| simple == ["String"])
}
