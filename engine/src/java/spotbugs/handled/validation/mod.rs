//! FindSecBugs' detector of a text changed after it was validated, as measured: in the order of the code of one
//! method, whatever the branches, a `replace`, `replaceAll` or `replaceFirst` of a `String` whose value
//! `Pattern.matcher` was handed before. The two are matched by what is written, and storing to a local or parameter
//! ends that.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::taint::lines::line as invoke_line;
use super::Found;
use super::calls::owner;
use crate::engine::source::named_children;
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

pub const PATTERN: &str = "MODIFICATION_AFTER_VALIDATION";
pub const MARKS: &[&str] = &["matcher"];
const CHANGES: &[&str] = &["replace", "replaceAll", "replaceFirst"];
const MESSAGE: &str = "String is modified after validation and not before it. Tricky attackers may pass \
                       malicious strings which bypass validation.";

/// The text of a value. A field is the same value read by its name, after `this.` or after the class's name, and a
/// local or parameter of that name is another.
fn written(context: &Context, own: &str, node: Node) -> String {
    let value = unwrap(node);
    let text = context.text(value).split_whitespace().collect::<String>();
    let class = own.rsplit(['.', '$']).next().unwrap_or(own);
    let outer = text.split_once(".this.").map(|(_, field)| field);
    let prefixes = ["this.".to_string(), format!("{class}.")];
    let own_field = prefixes.iter().find_map(|prefix| text.strip_prefix(prefix.as_str()));
    if let Some(field) = outer.or(own_field) {
        return format!("field {field}");
    }
    let mut head = value;
    while let Some(object) = head
        .child_by_field_name("object")
        .filter(|_| head.kind() == "field_access")
    {
        head = object;
    }
    let field = head.kind() == "identifier"
        && matches!(
            context.resolver.binding(head, context.text(head)),
            Some(Binding::Field(..))
        );
    match field {
        true => format!("field {text}"),
        false => text,
    }
}

pub fn check<'a>(context: &Context<'a>, own: &str, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut ordered: Vec<(usize, bool, Node<'a>)> = method
        .nodes
        .iter()
        .filter_map(|node| {
            let stores = matches!(node.kind(), "assignment_expression" | "variable_declarator");
            (stores || node.kind() == "method_invocation").then_some((node.end_byte(), stores, *node))
        })
        .collect();
    ordered.sort_by_key(|(end, stores, _)| (*end, *stores));
    let mut validated: Vec<String> = Vec::new();
    for (_, stores, node) in ordered {
        if stores {
            let target = node
                .child_by_field_name("left")
                .or_else(|| node.child_by_field_name("name"))
                .filter(|target| target.kind() == "identifier")
                .map(|target| context.text(target));
            validated.retain(|value| Some(value.as_str()) != target);
            continue;
        }
        let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
            continue;
        };
        if name != "matcher" && !CHANGES.contains(&name) {
            continue;
        }
        let called = context.resolver.resolve_call(node);
        let Some(class) = called.and_then(|call| owner(context, own, node, &call)) else {
            continue;
        };
        let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
        if class == "java.util.regex.Pattern" && name == "matcher" {
            validated.extend(arguments.first().map(|argument| written(context, own, *argument)));
        } else if class == "java.lang.String"
            && node
                .child_by_field_name("object")
                .is_some_and(|object| validated.contains(&written(context, own, object)))
        {
            found.push(Found::new(PATTERN, node, invoke_line(context, node), MESSAGE));
        }
    }
}
