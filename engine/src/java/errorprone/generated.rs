//! Error Prone's `-XepDisableWarningsInGeneratedCode`: findings below error level are dropped inside a declaration
//! that carries an annotation named `Generated`, and in a whole file when one of its top-level types carries one. An
//! annotation whose `value` is an empty array names no generator and does not count. On a declaration other than a
//! type, a `Generated` that is not one of the known declaration annotations may be a type-use annotation, which
//! javac does not put on the declaration: the check goes back to Error Prone there.
use super::{CLASS_KINDS, Context, DECLARATIONS};
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

/// The checks at error level when the option is on (`--errorprone-quiet-generated`, comma separated); `None` when it is off.
pub fn quiet_checks(request: &crate::engine::request::Request) -> Option<Vec<String>> {
    let listed = request.text("--errorprone-quiet-generated")?;
    Some(
        listed
            .split(',')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect(),
    )
}

/// What one declaration's annotations say about generated code.
#[derive(PartialEq, Clone, Copy)]
pub enum Marked {
    No,
    Yes,
    /// A `Generated` annotation of a type the engine cannot place: a type-use annotation is not on the declaration.
    Unsure,
}

/// The annotations Error Prone sees on the declarations it scans, all applicable to declarations.
const DECLARATION_GENERATED: &[&str] = &[
    "javax.annotation.Generated",
    "javax.annotation.processing.Generated",
    "jakarta.annotation.Generated",
    "lombok.Generated",
];

/// The annotation's name as javac reads it: its identifiers joined by dots, without comments or spaces.
fn spelled(context: &Context, name: Node) -> String {
    let mut parts = Vec::new();
    crate::engine::source::walk(name, |part| {
        if part.kind() == "identifier" {
            parts.push(context.text(part).to_string());
        }
    });
    parts.join(".")
}

fn names_generator(context: &Context, annotation: Node) -> bool {
    let Some(name) = annotation.child_by_field_name("name") else {
        return false;
    };
    if spelled(context, name).rsplit('.').next() != Some("Generated") {
        return false;
    }
    let Some(arguments) = annotation.child_by_field_name("arguments") else {
        return true;
    };
    let values: Vec<Node> = named_children(arguments)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let value = match values.as_slice() {
        [single] if single.kind() != "element_value_pair" => Some(*single),
        pairs => pairs
            .iter()
            .find(|pair| {
                pair.child_by_field_name("key")
                    .is_some_and(|key| context.text(key) == "value")
            })
            .and_then(|pair| pair.child_by_field_name("value")),
    };
    value.is_none_or(|value| {
        value.kind() != "element_value_array_initializer"
            || named_children(value)
                .iter()
                .any(|part| !part.kind().ends_with("comment"))
    })
}

fn marked(context: &Context, declaration: Node) -> Marked {
    let Some(modifiers) = crate::java::helpers::modifiers(declaration) else {
        return Marked::No;
    };
    let found: Vec<Node> = children(modifiers)
        .into_iter()
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation") && names_generator(context, *part))
        .collect();
    if found.is_empty() {
        return Marked::No;
    }
    if CLASS_KINDS.contains(&declaration.kind()) {
        return Marked::Yes;
    }
    let known = found.iter().any(|annotation| {
        let written = annotation
            .child_by_field_name("name")
            .map(|name| spelled(context, name))
            .unwrap_or_default();
        context
            .resolver
            .class_name(declaration, &written)
            .is_some_and(|full| DECLARATION_GENERATED.contains(&full.as_str()))
    });
    if known { Marked::Yes } else { Marked::Unsure }
}

/// Whether a top-level type of the file is generated: Error Prone then treats the whole file as generated.
pub fn whole_file(context: &Context) -> bool {
    children(context.file.tree.root_node())
        .into_iter()
        .any(|part| CLASS_KINDS.contains(&part.kind()) && marked(context, part) == Marked::Yes)
}

/// Whether the declaration's scope in javac's tree holds the node: a for-each loop's variable is a declaration of its
/// own, without the loop's expression and body.
fn covers(declaration: Node, node: Node) -> bool {
    if declaration.kind() != "enhanced_for_statement" {
        return true;
    }
    declaration
        .child_by_field_name("value")
        .is_none_or(|value| node.end_byte() <= value.start_byte())
}

/// Whether Error Prone sees the node as generated code.
pub fn within(context: &Context, node: Node) -> Marked {
    if whole_file(context) {
        return Marked::Yes;
    }
    let mut answer = Marked::No;
    let mut current = Some(node);
    while let Some(at) = current {
        if DECLARATIONS.contains(&at.kind()) && covers(at, node) {
            match marked(context, at) {
                Marked::Yes => return Marked::Yes,
                Marked::Unsure => answer = Marked::Unsure,
                Marked::No => {}
            }
        }
        current = parent(at);
    }
    answer
}

/// Whether a declaration around the offset is generated; the check reported there without its matched node, so the
/// engine cannot tell whether Error Prone's path to that node passes through the declaration.
pub fn around_offset(context: &Context, offset: usize) -> bool {
    let root = context.file.tree.root_node();
    root.descendant_for_byte_range(offset, offset)
        .is_some_and(|node| within(context, node) != Marked::No)
}
