//! InlineMeInliner: a use of a method or constructor annotated `@InlineMe` (by simple name) is reported with the
//! replacement inlined, the way Error Prone 2.50.0's `Inliner` writes it with its default options: no API prefixes,
//! call sites with comments skipped, no compile check of the fix. A use the engine cannot follow goes back to Error
//! Prone: one that does not resolve, a replacement javac would read differently, and the uses where Error Prone fails.
use crate::engine::source::Up;
mod api;
mod kinds;
mod template;
mod uses;

use super::Context;
use super::fixes::Fix;
use super::namefixes::{Ident, find_ident};
use super::may_report::has_word;
use super::nodes::token;
use api::{Inline, Unknown};
use kinds::{Parent, has_side_effect, inlining_requires_parentheses, kind_of, parent_of};
use crate::engine::source::{children, named_children, walk};
use crate::java::types::model::Method;
use template::{Site, Template};
use tree_sitter::Node;
use uses::{Target, spelled, target};

const CHECK: &str = "InlineMeInliner";

fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments").map(named_children).unwrap_or_default().into_iter().filter(|part| !part.kind().ends_with("comment")).collect()
}

/// Error Prone skips a use whose source, from `start` to `end`, holds a comment.
fn commented(node: Node, start: usize, end: usize) -> bool {
    let mut found = false;
    walk(node, |part| found |= part.kind().ends_with("comment") && start <= part.start_byte() && part.end_byte() <= end);
    found
}

/// A unicode escape javac reads where the engine's parse does not: anywhere outside a string or character literal,
/// or one that stands for a quote, a backslash or a line end. Error Prone sees other code there.
fn unsafe_escapes(text: &str, root: Node) -> bool {
    text.match_indices("\\u").any(|(at, _)| {
        let literal = root.descendant_for_byte_range(at, at + 2).and_then(|node| crate::engine::source::ancestor(node, &["string_literal", "character_literal"]).or(Some(node).filter(|node| matches!(node.kind(), "string_literal" | "character_literal"))));
        let digits: String = text[at + 1..].trim_start_matches('u').chars().take(4).collect();
        let decoded = u32::from_str_radix(&digits, 16).ok().filter(|_| digits.len() == 4).and_then(char::from_u32);
        literal.is_none() || decoded.is_none_or(|character| matches!(character, '"' | '\\' | '\'' | '\n' | '\r'))
    })
}

/// The node whose scope Error Prone looks in: the enclosing method's body start, else its class body. In a local or
/// anonymous class Error Prone does not see the enclosing method's locals, so a name found there is left to it.
fn scope_of(at: Node) -> (Node, bool) {
    let mut current = at;
    let mut found: Option<Node> = None;
    while let Some(up) = current.up() {
        match up.kind() {
            "class_body" | "enum_body" | "interface_body" | "enum_body_declarations" | "record_declaration" if found.is_none() => {
                found = Some(up);
            }
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" if found.is_none() => {
                found = Some(up.child_by_field_name("body").and_then(|body| body.child(0)).unwrap_or(up));
            }
            "block" | "lambda_expression" | "field_declaration" if found.is_some() => return (found.unwrap_or(up), true),
            "program" => break,
            _ => {}
        }
        current = up;
    }
    (found.unwrap_or(current), false)
}

/// `FindIdentifiers.findIdent(name, state, VAL_TYP)`, by the name javac gives what it finds: a variable's is its own.
/// Its scope is the class and the enclosing method's parameters: names declared in the method's body are not in it.
fn found_ident(context: &Context, at: Node, name: &str) -> Result<Option<String>, Unknown> {
    let (scope, local) = scope_of(at);
    let found = match find_ident(context, scope, name) {
        Ident::Class(full) => Some(full),
        Ident::Variable => Some(name.to_string()),
        Ident::Nothing => None,
    };
    if local && found.is_some() {
        return Err(Unknown);
    }
    Ok(found)
}

/// `SuggestedFixes.qualifyType(state, fix, name)`: the simple name when it already means the class, else the name
/// from its first class part whose simple name is free (imported) or means that class; `true` when it imports.
fn qualified(context: &Context, at: Node, name: &str) -> Result<(String, bool), Unknown> {
    let parts: Vec<&str> = name.split('.').collect();
    let simple = parts[parts.len() - 1];
    let means = |found: &Option<String>, full: &str| found.as_deref() == Some(full);
    if means(&found_ident(context, at, simple)?, name) {
        return Ok((simple.to_string(), false));
    }
    for (index, part) in parts.iter().enumerate() {
        if !part.starts_with(char::is_uppercase) {
            continue;
        }
        let prefix = parts[..=index].join(".");
        let found = found_ident(context, at, part)?;
        if found.is_none() {
            return Ok((parts[index..].join("."), true));
        }
        if means(&found, &prefix) {
            return Ok((parts[index..].join("."), false));
        }
    }
    Ok((name.to_string(), false))
}

/// The parts of a call or `new` the replacement needs: its range, the receiver's end and text, the arguments.
struct Use<'t> {
    start: usize,
    end: usize,
    at: usize,
    receiver: Option<Node<'t>>,
    receiver_end: usize,
    receiver_text: String,
    arguments: Vec<Node<'t>>,
}

fn use_of<'t>(context: &Context, node: Node<'t>) -> Result<Use<'t>, Unknown> {
    let list = node.child_by_field_name("arguments").ok_or(Unknown)?;
    let object = node.child_by_field_name("object");
    let mut found = Use { start: node.start_byte(), end: node.end_byte(), at: list.start_byte(), receiver: object, receiver_end: 0, receiver_text: String::new(), arguments: arguments(node) };
    match node.kind() {
        "method_invocation" => {
            let end = match children(node).into_iter().find(|part| part.kind() == "super") {
                Some(word) if object.is_some() => word.end_byte(),
                _ => object.map_or(0, |object| object.end_byte()),
            };
            if let Some(object) = object {
                found.receiver_end = end;
                found.receiver_text = context.file.text[object.start_byte()..end].to_string();
            }
        }
        "enum_constant" => {
            found.receiver = None;
            found.start = list.start_byte();
            found.end = list.end_byte();
            found.receiver_text = "new null".to_string();
        }
        "explicit_constructor_invocation" => {
            if node.child_by_field_name("type_arguments").is_some() {
                return Err(Unknown);
            }
            found.end = list.end_byte();
            match object {
                Some(object) => {
                    found.receiver_end = object.end_byte();
                    found.receiver_text = context.text(object).to_string();
                }
                None => found.receiver_text = context.text(node.child_by_field_name("constructor").ok_or(Unknown)?).to_string(),
            }
        }
        _ => {
            let kind = node.child_by_field_name("type").ok_or(Unknown)?;
            if children(node).iter().any(|part| matches!(part.kind(), "annotation" | "marker_annotation")) || kind.kind() == "annotated_type" {
                return Err(Unknown);
            }
            found.receiver = None;
            found.at = token(node, "new").ok_or(Unknown)?.start_byte();
            found.receiver_text = format!("new {}", context.text(kind));
        }
    }
    Ok(found)
}

/// `Inliner.match` for a call or `new` of a member with the `@InlineMe` values `inline`.
fn inline_use(context: &Context, node: Node, method: &Method, inline: &Inline, message: &str) -> Result<(), Unknown> {
    let found = use_of(context, node)?;
    if commented(node, found.start, found.end) {
        return Ok(());
    }
    let source = context.file.text.as_str();
    let around = parent_of(source, node).ok_or(Unknown)?;
    let template = Template::parse(&inline.replacement)?;
    let imports = std::cell::Cell::new(false);
    let qualify = |name: &str| {
        let (written, imported) = qualified(context, node, name)?;
        imports.set(imports.get() || imported);
        Ok(written)
    };
    if inline.replacement == "this" && !found.receiver_text.is_empty() {
        if let Parent::Statement(statement) = around {
            let statement = statement.ok_or(Unknown)?;
            if found.receiver.is_none_or(|receiver| !has_side_effect(source, receiver)) {
                let fix = Fix::new().delete(statement.start_byte(), statement.end_byte());
                context.report_fixed(CHECK, node, statement.start_byte(), message, &[fix]);
                return Ok(());
            }
        }
    }
    let names: Vec<String> = if method.names.len() == method.parameters.len() { method.names.clone() } else { (0..method.parameters.len()).map(|at| format!("arg{at}")).collect() };
    let site = Site {
        receiver: found.receiver_text.clone(),
        has_receiver: found.receiver.is_some(),
        arguments: found.arguments.iter().map(|argument| (context.text(*argument), kind_of(source, *argument))).collect(),
        around,
        varargs: method.varargs,
    };
    let Some(text) = template::inlined(&template, inline, &names, &site, &qualify)? else { return Ok(()) };
    let text = if inlining_requires_parentheses(around, template.kind()) { format!("({text})") } else { text };
    let start = if site.has_receiver && inline.replacement.starts_with("this.") { found.receiver_end } else { found.start };
    let fix = Fix::replace(start, found.end, text);
    let fix = if imports.get() { fix.with_imports() } else { fix };
    context.report_fixed(CHECK, node, found.at, message, &[fix]);
    Ok(())
}

/// `Inliner.matchMemberReference`: `x::old` becomes `x::new` for a replacement `this.new()` without imports.
fn inline_reference(context: &Context, node: Node, inline: &Inline, message: &str) -> Result<(), Unknown> {
    if !inline.imports.is_empty() || !inline.static_imports.is_empty() || commented(node, node.start_byte(), node.end_byte()) {
        return Ok(());
    }
    let qualifier = children(node).into_iter().next().ok_or(Unknown)?;
    let Some(name) = Template::parse(&inline.replacement)?.this_call() else { return Ok(()) };
    let fix = Fix::replace(qualifier.end_byte(), node.end_byte(), format!("::{name}"));
    context.report_fixed(CHECK, node, node.start_byte(), message, &[fix]);
    Ok(())
}

/// Whether a method reference to the member can be reported: its `@InlineMe` replacement is `this.name()` and imports
/// nothing.
fn reference_reports(context: &Context, class: &str, method: &Method) -> Result<bool, Unknown> {
    if method.is_static || !api::marked(method) {
        return Ok(false);
    }
    let Some(inline) = api::inline(context, class, method)? else { return Ok(false) };
    Ok(inline.imports.is_empty() && inline.static_imports.is_empty() && Template::parse(&inline.replacement)?.this_call().is_some())
}

fn check_use(context: &Context, node: Node) -> Result<(), Unknown> {
    let (class, method) = match target(context, node)? {
        Target::Member(class, method) => (class, method),
        Target::Candidates(candidates) => {
            for (class, method) in &candidates {
                if reference_reports(context, class, method)? {
                    return Err(Unknown);
                }
            }
            return Ok(());
        }
        Target::Failing(class, method) => return if api::inline(context, &class, &method)?.is_some() { Err(Unknown) } else { Ok(()) },
        Target::None => return Ok(()),
    };
    if node.kind() == "method_reference" && method.is_static {
        return Ok(());
    }
    let Some(inline) = api::inline(context, &class, &method)? else { return Ok(()) };
    if node.kind() == "method_reference" && (!inline.imports.is_empty() || !inline.static_imports.is_empty()) {
        return Ok(());
    }
    let message = api::message(context, &class, &method)?;
    match node.kind() {
        "method_reference" => inline_reference(context, node, &inline, &message),
        _ => inline_use(context, node, &method, &inline, &message),
    }
}

/// The check over a file: only uses that spell the name of an `@InlineMe` member of the run are resolved.
pub fn inline_me_inliner(context: &Context, root: Node) {
    let index = context.resolver.index;
    let names = index.inline_me_names();
    let text = context.file.text.as_str();
    if index.manifest_paths {
        context.hand_back(CHECK, root);
        return;
    }
    if names.is_empty() {
        return;
    }
    let named = names.iter().any(|name| has_word(text, name));
    let escaped = text.contains("\\u");
    if !named && !escaped {
        return;
    }
    if named && root.has_error() || escaped && unsafe_escapes(text, root) {
        context.hand_back(CHECK, root);
        return;
    }
    if !named {
        return;
    }
    walk(root, |node| {
        if spelled(context, node, names) && check_use(context, node).is_err() {
            context.hand_back(CHECK, node);
        }
    });
}
