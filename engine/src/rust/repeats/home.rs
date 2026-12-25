use crate::engine::source::{SourceFile, named_children, parent};
use crate::repeated::{Home, Reach};
use crate::rust::attributes;
use crate::rust::typed::{Values, generic, reach};
use tree_sitter::Node;

const NOT_PLAIN: &[&str] = &["async", "unsafe"];

fn alone(body: Node) -> bool {
    let statement = |child: &Node| !child.kind().ends_with("comment") && child.kind() != "attribute_item";
    named_children(body).iter().filter(|child| statement(child)).count() == 1
}

fn conditional(file: &SourceFile, item: Node) -> bool {
    attributes(file, item).iter().any(|attribute| attribute.contains("cfg"))
}

fn plain(file: &SourceFile, method: Node) -> bool {
    let modifiers = named_children(method)
        .into_iter()
        .find(|child| child.kind() == "function_modifiers");
    let written = modifiers.map_or("", |modifiers| file.text_of(modifiers));
    let bare = written.split_whitespace().all(|word| !NOT_PLAIN.contains(&word));
    bare && method.child_by_field_name("type_parameters").is_none()
}

fn specialised(file: &SourceFile, implementation: Node) -> bool {
    let kind = implementation.child_by_field_name("type");
    let arguments = kind.and_then(|kind| kind.child_by_field_name("type_arguments"));
    arguments
        .into_iter()
        .flat_map(named_children)
        .any(|argument| argument.kind() != "lifetime" && !generic(file, argument, file.text_of(argument)))
}

fn borrows(receiver: Node, file: &SourceFile) -> bool {
    let written: String = file.text_of(receiver).split_whitespace().collect();
    receiver.kind() == "self_parameter" || written == "self:&Self"
}

fn callable<'f>(
    values: &Values<'_, 'f>,
    method: Node<'f>,
    implementation: Node<'f>,
    subject: &str,
    name: &str,
) -> Reach {
    let file = values.file;
    let receiver = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let borrowed = receiver.into_iter().any(|only| borrows(only, file)) && !values.project.may_change(subject, name);
    let cut = conditional(file, method) || conditional(file, implementation) || specialised(file, implementation);
    if !borrowed || cut || !plain(file, method) {
        return Reach::Nowhere;
    }
    match implementation.child_by_field_name("trait") {
        Some(named) => values
            .kind(named)
            .map_or(Reach::Everywhere, |id| values.project.trait_reach(&id)),
        None => reach(file, method),
    }
}

pub fn answering<'f>(values: &Values<'_, 'f>, condition: Node<'f>, subject: &str, negated: bool) -> Option<Home> {
    let mut negated = negated;
    let mut held = parent(condition)?;
    while matches!(held.kind(), "parenthesized_expression" | "unary_expression") {
        if held.kind() == "unary_expression" {
            values.file.text_of(held).starts_with('!').then_some(())?;
            negated = !negated;
        }
        held = parent(held)?;
    }
    while matches!(held.kind(), "return_expression" | "expression_statement") {
        held = parent(held)?;
    }
    let method =
        parent(held).filter(|outer| outer.kind() == "function_item" && held.kind() == "block" && alone(held))?;
    let implementation = parent(method)
        .and_then(parent)
        .filter(|outer| outer.kind() == "impl_item")?;
    let parameters = named_children(method.child_by_field_name("parameters")?);
    let only = parameters
        .iter()
        .filter(|child| !child.kind().ends_with("comment"))
        .count()
        == 1;
    let name = values.file.text_of(method.child_by_field_name("name")?);
    let reach = callable(values, method, implementation, subject, name);
    let owner = values.project.shapes.get(subject)?;
    only.then(|| Home {
        method: format!("{}::{name}", owner.name),
        negated,
        reach,
    })
}
