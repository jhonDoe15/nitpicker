//! A `Boolean` method whose own doc comment or `@Nullable` says it returns null (#4166): callers are told to check,
//! so the finding drops to low priority, unless a call in the same file may unbox the result.
use super::super::Context;
use crate::engine::source::{ancestor, parent, walk};
use crate::java::helpers::annotation_names;
use crate::java::types::model::Type;
use tree_sitter::Node;

const DENIALS: &[&str] = &["never", "not", "non", "isn", "doesn", "won", "cannot"];
const BEFORE: &[&str] = &["or", "return", "returns", "and"];
const AFTER: &[&str] = &[
    "if",
    "when",
    "to",
    "for",
    "meaning",
    "otherwise",
    "on",
    "where",
    "while",
    "in",
];

/// The words of the `@return` text, without inline tags and HTML.
fn told(context: &Context, method: Node) -> Vec<String> {
    let doc = method
        .prev_named_sibling()
        .filter(|comment| comment.kind() == "block_comment")
        .map(|comment| context.text(comment));
    let Some(doc) = doc.filter(|doc| doc.starts_with("/**")) else {
        return Vec::new();
    };
    let mut plain = doc.replace('*', " ");
    for tag in [
        "{@code",
        "{@literal",
        "{@linkplain",
        "{@link",
        "<code>",
        "</code>",
        "<tt>",
        "</tt>",
        "}",
    ] {
        plain = plain.replace(tag, " ");
    }
    let joined = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let section = joined
        .split(" @")
        .find_map(|part| part.strip_prefix("return "))
        .unwrap_or_default()
        .to_lowercase();
    section
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// Whether the text names `null` as what comes back, not as something said about an input.
fn says_null(context: &Context, method: Node) -> bool {
    let words = told(context, method);
    if words.iter().any(|word| DENIALS.contains(&word.as_str())) {
        return false;
    }
    let listed = |list: &[&str], at: Option<usize>| {
        at.and_then(|at| words.get(at))
            .is_some_and(|word| list.contains(&word.as_str()))
    };
    words
        .iter()
        .enumerate()
        .filter(|(_, word)| *word == "null")
        .any(|(at, _)| {
            let gives = at == 0 || listed(BEFORE, at.checked_sub(1));
            let conditional = listed(AFTER, Some(at + 1)) && !listed(&["is", "are", "was"], at.checked_sub(1));
            gives || conditional
        })
}

fn annotated_nullable(context: &Context, method: Node) -> bool {
    annotation_names(context.file, method)
        .into_iter()
        .any(|name| matches!(name.rsplit('.').next(), Some("Nullable" | "CheckForNull")))
}

fn boxed(context: &Context, written: Option<Node>) -> bool {
    written.is_some_and(|written| {
        matches!(
            context.text(written),
            "Boolean" | "java.lang.Boolean" | "Object" | "var"
        )
    })
}

/// Whether a call's result surely stays an object where it goes: anything else may unbox it.
fn kept(context: &Context, call: Node) -> bool {
    let mut value = call;
    while let Some(around) = parent(value).filter(|around| around.kind() == "parenthesized_expression") {
        value = around;
    }
    let Some(holder) = parent(value) else { return false };
    match holder.kind() {
        "expression_statement" => true,
        "variable_declarator" => boxed(
            context,
            parent(holder).and_then(|declaration| declaration.child_by_field_name("type")),
        ),
        "return_statement" => {
            ancestor(holder, &["lambda_expression"]).is_none()
                && boxed(
                    context,
                    ancestor(holder, &["method_declaration"]).and_then(|method| method.child_by_field_name("type")),
                )
        }
        "assignment_expression" => {
            let left = holder
                .child_by_field_name("left")
                .and_then(|left| context.resolver.type_of(left));
            matches!(left, Some(Type::Class(name, _)) if name == "java.lang.Boolean")
        }
        "binary_expression" => ["left", "right"].iter().any(|side| {
            holder
                .child_by_field_name(side)
                .is_some_and(|side| side.kind() == "null_literal")
        }),
        "argument_list" => parent(holder).is_some_and(|outer| {
            let receiver = outer.child_by_field_name("object").map(|object| context.text(object));
            matches!(
                receiver,
                Some("Objects" | "Optional" | "Boolean.TRUE" | "Boolean.FALSE")
            )
        }),
        _ => false,
    }
}

/// Whether the method's finding drops to low priority.
pub fn tri_state(context: &Context, method: Node) -> bool {
    if method.kind() != "method_declaration" || !(says_null(context, method) || annotated_nullable(context, method)) {
        return false;
    }
    let Some(name) = method.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let mut unboxed = false;
    walk(context.file.tree.root_node(), |node| {
        let named = node.kind() == "method_invocation"
            && node
                .child_by_field_name("name")
                .is_some_and(|called| context.text(called) == name);
        unboxed |= named && !kept(context, node);
    });
    !unboxed
}
