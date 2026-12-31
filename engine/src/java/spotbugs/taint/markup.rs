//! POTENTIAL_XML_INJECTION, measured on test code: `append(String)` of a `StringBuilder` or `StringBuffer` that holds a
//! tag, with a value that is not safe; priority 2 for unknown and tainted values alike.
//!
//! - A constant string holds a tag when it has a `<` with a `>` anywhere after it: `<a>`, `</a>`, `a < b > c`. A tag
//!   spread over two `append` calls is none, nor is one handed to `new StringBuilder(..)`.
//! - The mark stays while safe text is appended and is gone once an unsafe value is: of two unsafe values after one
//!   tag, the first is reported. It follows the builder through locals, `toString` and methods of the run that
//!   return it.
//! - Where two paths meet it stays when both have it, or when one has it and both values are safe. The branches of `?:`
//!   lose it.
//! - javac writes a string `+` as such calls up to release 8; from release 9 on it is one `invokedynamic` call and no
//!   sink.
//!
//! The hardened engine leaves out a value that was escaped in the same method (`escape(x)`, `x.replace("<", ..)`).
use super::Value;
use super::flow::Flow;
use super::injection::Sink;
use crate::engine::source::{children, parent, walk};
use crate::java::helpers::arguments;
use crate::java::spotbugs::observed::local_values;
use crate::java::spotbugs::{Context, hardened};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "POTENTIAL_XML_INJECTION";
const BUILDERS: &[&str] = &["java.lang.StringBuilder", "java.lang.StringBuffer"];
const ESCAPES: &[&str] = &["escape", "encode", "sanitize"];
const REVERSES: &[&str] = &["un", "de", "not", "no"];
/// The methods of a string that bring no tag back.
const KEEPS: &[&str] = &["replace", "replaceAll", "strip", "substring", "toString", "trim"];
const DEPTH: usize = 6;

fn tagged(text: &str) -> bool {
    text.find('<').is_some_and(|open| text[open..].contains('>'))
}

/// The value of constant text.
pub fn constant(text: &str) -> Value {
    Value {
        markup: tagged(text),
        ..Value::SAFE
    }
}

/// A field's value, with the text it holds when that is a constant.
pub fn held(value: Value, text: Option<&str>) -> Value {
    Value {
        markup: text.map_or(value.markup, tagged),
        ..value
    }
}

pub fn builds(owner: &str) -> bool {
    BUILDERS.contains(&owner)
}

/// Whether a builder holds a tag after it took in the arguments of a call.
pub fn after(builder: Value, taken: &[Value]) -> bool {
    taken.iter().fold(builder.markup, |markup, value| match value.plain() {
        true => markup || value.markup,
        false => markup && value.markup,
    })
}

const NAMED: &str = "java/lang/StringBuilder.append(Ljava/lang/String;)Ljava/lang/StringBuilder;";

pub fn is_text(context: &Context, node: Node) -> bool {
    let kind = context.resolver.type_of(node);
    kind.is_some_and(|kind| kind.name() == "java.lang.String")
}

fn joins(context: &Context, node: Node) -> bool {
    let operator = node.child_by_field_name("operator").map(|sign| context.text(sign));
    match node.kind() {
        "binary_expression" => operator == Some("+") && is_text(context, node),
        "assignment_expression" => operator == Some("+=") && is_text(context, node),
        _ => false,
    }
}

/// The outermost string `+` and `+=` of a body that javac compiles to `append` calls.
pub fn joined<'t>(context: &Context, body: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut pending = vec![(body, false)];
    while let Some((node, within)) = pending.pop() {
        if matches!(node.kind(), "class_body" | "lambda_expression") && node != body {
            continue;
        }
        let joins = joins(context, node) && context.resolver.constant_string(node).is_none();
        if joins && !within {
            found.push(node);
        }
        let within = joins || (within && node.kind() == "parenthesized_expression");
        pending.extend(children(node).into_iter().map(|part| (part, within)));
    }
    found
}

/// What a constant expression of texts and characters holds; a part of another kind counts as empty.
pub fn folded_text(context: &Context, node: Node) -> String {
    let node = unwrap(node);
    match (context.resolver.constant_string(node), node.kind()) {
        (Some(text), _) => text,
        (None, "binary_expression") => ["left", "right"]
            .iter()
            .filter_map(|side| node.child_by_field_name(side))
            .map(|side| folded_text(context, side))
            .collect(),
        (None, "character_literal") => context.text(node).trim_matches('\'').to_string(),
        _ => String::new(),
    }
}

/// The parts javac appends for a string `+`, in order.
fn parts<'a>(flow: &Flow<'_, '_, 'a>, node: Node<'a>, found: &mut Vec<Node<'a>>) {
    let inner = unwrap(node);
    if !joins(flow.context(), inner) || flow.folded(inner) {
        found.push(node);
        return;
    }
    for side in ["left", "right"]
        .iter()
        .filter_map(|side| inner.child_by_field_name(side))
    {
        parts(flow, side, found);
    }
}

/// The unsafe strings a `+` appends right after a tag, each as a sink of its own.
pub fn appended<'a>(context: &Context, flow: &Flow<'_, '_, 'a>, join: Node<'a>) -> Vec<(Node<'a>, Sink)> {
    let mut listed = Vec::new();
    parts(flow, join, &mut listed);
    let mut builder = Value::SAFE;
    let mut found = Vec::new();
    for part in listed {
        let value = match context.resolver.type_of(part) {
            Some(Type::Primitive(_)) => Value::SAFE,
            _ if is_text(context, part) || flow.value(part).plain() => flow.value(part),
            _ => Value::UNKNOWN,
        };
        if builder.markup && is_text(context, part) && !value.plain() {
            let sink = Sink {
                pattern: PATTERN,
                positions: vec![0],
                receiver: false,
                header: false,
                markup: false,
                appended: true,
                named: NAMED.to_string(),
            };
            found.push((part, sink));
        }
        builder = Value {
            markup: after(builder, &[value]),
            ..builder.merge(value)
        };
    }
    found
}

/// Whether the strings of a file can hold a tag: one of its literals has a `<` and one a `>`, or it names a constant
/// that holds a tag. Such a constant is known by a name without a lower-case letter, so that not every name is looked
/// up.
pub fn anywhere(context: &Context) -> bool {
    let (mut opens, mut closes, mut named) = (false, false, false);
    walk(context.file.tree.root_node(), |node| match node.kind() {
        "string_literal" | "text_block" | "character_literal" => {
            let text = context.text(node);
            opens |= text.contains('<');
            closes |= text.contains('>');
        }
        "identifier" if !named && !(opens && closes) => {
            let name = context.text(node);
            let shouted = name.len() > 1 && !name.contains(char::is_lowercase);
            let whole = parent(node)
                .filter(|above| above.kind() == "field_access" && above.child_by_field_name("field") == Some(node))
                .unwrap_or(node);
            named = shouted
                && context
                    .resolver
                    .constant_string(whole)
                    .is_some_and(|text| tagged(&text));
        }
        _ => {}
    });
    named || (opens && closes)
}

/// The words of a name in camel case, in lower case.
fn words(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = false;
    for letter in name.chars() {
        let starts = letter.is_uppercase() && before;
        before = !letter.is_uppercase();
        match words.last_mut().filter(|_| !starts) {
            Some(word) => word.extend(letter.to_lowercase()),
            None => words.push(letter.to_lowercase().collect()),
        }
    }
    words
}

/// Whether a method's name says that it escapes: `escape`, `escapeXml`, `htmlEncode`, but not `unescape` or `unEscape`.
fn escapes(name: &str) -> bool {
    let words = words(name);
    words.iter().any(|word| ESCAPES.contains(&word.as_str()))
        && !words.iter().any(|word| REVERSES.contains(&word.as_str()))
}

/// Whether a call replaces every `<`.
fn replaces(context: &Context, name: &str, call: Node) -> bool {
    let given = arguments(call);
    let taken = given.first().is_some_and(|taken| match taken.kind() {
        "character_literal" => context.text(*taken) == "'<'",
        _ => context.resolver.constant_string(*taken).as_deref() == Some("<"),
    });
    matches!(name, "replace" | "replaceAll") && taken
}

/// Whether a value is one that was escaped: by a call, also one before it in a chain of `KEEPS`, on every arm of a `?:`
/// that is no constant, or in every value a local may hold.
fn escaped(context: &Context, value: Node, depth: usize) -> bool {
    let value = unwrap(value);
    let next = |inner: Node| depth < DEPTH && escaped(context, inner, depth + 1);
    let fixed =
        |inner: &Node| unwrap(*inner).kind() == "null_literal" || context.resolver.constant_string(*inner).is_some();
    let all = |values: Vec<Node>| {
        let open: Vec<Node> = values.into_iter().filter(|value| !fixed(value)).collect();
        !open.is_empty() && open.into_iter().all(next)
    };
    match value.kind() {
        "method_invocation" => {
            let name = value.child_by_field_name("name").map_or("", |name| context.text(name));
            let puts_back = arguments(value)
                .into_iter()
                .skip(1)
                .any(|given| context.text(given).contains('<'));
            escapes(name)
                || replaces(context, name, value)
                || (KEEPS.contains(&name) && !puts_back && value.child_by_field_name("object").is_some_and(next))
        }
        "ternary_expression" => all(["consequence", "alternative"]
            .iter()
            .filter_map(|arm| value.child_by_field_name(arm))
            .collect()),
        "identifier" => {
            let name = context.text(value);
            let local = matches!(context.resolver.binding(value, name), Some(Binding::Local(_)));
            local && all(local_values(context, value, name))
        }
        _ => false,
    }
}

/// Whether the hardened engine sees that the appended value is escaped.
pub fn harmless(context: &Context, append: Node, sink: &Sink) -> bool {
    let value = match sink.appended {
        true => Some(append),
        false => arguments(append).first().copied(),
    };
    hardened() && value.is_some_and(|value| escaped(context, value, 0))
}
