//! FS_BAD_DATE_FORMAT_FLAG_COMBO rebuilt from what SpotBugs 4.9.8 reports on test code. The pattern given to
//! `new SimpleDateFormat`, `SimpleDateFormat.applyPattern` / `applyLocalizedPattern`, `DateTimeFormatter.ofPattern`
//! or commons-lang3's `FastDateFormat.getInstance`, when its value is known the way format strings are known
//! (`formats::locals`, `+` of constants and `final` locals javac folds, and `trim()` of such a value), is bad when, outside quoted text, it has `h` or `K` without `a`, `H` or `k` with `a`, or
//! `Y` with `M` or `d` and without `w`. Priority 2, for each call with a bad pattern, on its line; calls on one
//! line with the same pattern and method are one finding; the SARIF place is the called method, named in full, with the package of the file after a `|`.
use super::super::formats::locals;
use super::super::idioms::Compiled;
use super::super::{Context, names};
use crate::java::javac::locals as locals_of_javac;
use crate::java::types::expr::unwrap;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const PATTERN: &str = "FS_BAD_DATE_FORMAT_FLAG_COMBO";
const SIMPLE: &str = "java.text.SimpleDateFormat";
const FORMATTER: &str = "java.time.format.DateTimeFormatter";
const FAST: &str = "org.apache.commons.lang3.time.FastDateFormat";

fn unquoted(pattern: &str) -> String {
    let mut quoted = false;
    pattern
        .chars()
        .filter(|letter| {
            if *letter == '\'' {
                quoted = !quoted;
                false
            } else {
                !quoted
            }
        })
        .collect()
}

pub fn bad(pattern: &str) -> bool {
    let letters = unquoted(pattern);
    let has = |letter: char| letters.contains(letter);
    let marker = has('a');
    ((has('h') || has('K')) && !marker)
        || ((has('H') || has('k')) && marker)
        || (has('Y') && !has('w') && (has('M') || has('d')))
}

/// The called method as SpotBugs names it, when the call takes a date pattern first.
fn sink(context: &Context, node: Node) -> Option<String> {
    let resolver = context.resolver;
    let arguments = node.child_by_field_name("arguments")?;
    let listed: Vec<Node> = crate::engine::source::named_children(arguments);
    let first = listed.first()?;
    if !resolver
        .type_of(*first)
        .is_some_and(|kind| kind.name() == "java.lang.String")
    {
        return None;
    }
    let shown = |kinds: Vec<String>| kinds.join(", ");
    match node.kind() {
        "object_creation_expression" if node.child_by_field_name("body").is_none() => {
            let made = resolver.type_node(node.child_by_field_name("type")?)?.name();
            if made != SIMPLE {
                return None;
            }
            let kinds = listed
                .iter()
                .map(|argument| {
                    resolver
                        .type_of(*argument)
                        .map_or_else(|| "?".to_string(), |kind| names::simple(context, &kind.erased()))
                })
                .collect();
            Some(format!("new {SIMPLE}({})", shown(kinds)))
        }
        "method_invocation" => {
            let call = resolver.resolve_call(node)?;
            let name = call.method.name.as_str();
            let wanted = match name {
                "applyPattern" | "applyLocalizedPattern" => resolver.index.is_subtype(&call.declaring, SIMPLE),
                "ofPattern" => call.declaring == FORMATTER,
                "getInstance" => call.declaring == FAST,
                _ => false,
            };
            let kinds = call
                .method
                .parameters
                .iter()
                .map(|kind| names::simple(context, kind))
                .collect();
            wanted.then(|| format!("{}.{name}({})", names::binary(context, &call.declaring), shown(kinds)))
        }
        _ => None,
    }
}

/// The value javac folds a `+` of constants to, `final` locals with constant values included.
fn folded(context: &Context, node: Node) -> Option<String> {
    let node = unwrap(node);
    if let Some(text) = context.resolver.constant_string(node) {
        return Some(text);
    }
    match node.kind() {
        "binary_expression"
            if node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "+") =>
        {
            if !context
                .resolver
                .type_of(node)
                .is_some_and(|kind| kind.name() == "java.lang.String")
            {
                return None;
            }
            Some(format!(
                "{}{}",
                folded(context, node.child_by_field_name("left")?)?,
                folded(context, node.child_by_field_name("right")?)?
            ))
        }
        "method_invocation"
            if node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "trim")
                && node
                    .child_by_field_name("arguments")
                    .is_some_and(|arguments| arguments.named_child_count() == 0) =>
        {
            Some(folded(context, node.child_by_field_name("object")?)?.trim().to_string())
        }
        "decimal_integer_literal" | "true" | "false" => Some(context.text(node).to_string()),
        "character_literal" => context
            .text(node)
            .strip_prefix('\'')
            .and_then(|text| text.strip_suffix('\''))
            .filter(|text| !text.starts_with('\\'))
            .map(String::from),
        "identifier" => {
            let scopes = super::scopes(context);
            let locals_of_javac::Found::Local(declarator) =
                locals_of_javac::declaration(context.resolver, scopes, node, context.text(node))?
            else {
                return None;
            };
            if !locals_of_javac::constant(context.resolver, scopes, declarator) {
                return None;
            }
            folded(context, declarator.child_by_field_name("value")?)
        }
        _ => None,
    }
}

fn value(context: &Context, flows: &mut HashMap<usize, locals::Values>, node: Node) -> Option<String> {
    locals::value(context, flows, node).or_else(|| {
        matches!(unwrap(node).kind(), "binary_expression" | "method_invocation")
            .then(|| folded(context, node))
            .flatten()
    })
}

/// `a(int, String)` for `p.A.a(int, String)`, `A()` for `new p.A()`.
fn short(label: &str) -> String {
    let label = label.strip_prefix("new ").unwrap_or(label);
    let open = label.find('(').unwrap_or(label.len());
    let name = label[..open].rsplit('.').next().unwrap_or_default();
    format!("{name}{}", &label[open..])
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut flows = HashMap::new();
    for method in methods {
        let mut seen = HashSet::new();
        for node in method
            .nodes
            .iter()
            .copied()
            .filter(|node| matches!(node.kind(), "object_creation_expression" | "method_invocation"))
        {
            let Some(called) = sink(context, node) else { continue };
            let Some(first) = node
                .child_by_field_name("arguments")
                .and_then(|arguments| arguments.named_child(0))
            else {
                continue;
            };
            let Some(pattern) = value(context, &mut flows, first).filter(|pattern| bad(pattern)) else {
                continue;
            };
            let line = node
                .child_by_field_name("name")
                .filter(|_| node.kind() == "method_invocation")
                .map_or_else(|| context.line(node), |name| context.line(name));
            if !seen.insert((line, called.clone(), pattern.clone())) {
                continue;
            }
            let used = short(&method.label);
            let message = format!("The '{pattern}' date format string may lead to unexpected behavior used in {used}");
            let place = format!("function:{called}|{}@{called}", context.resolver.scope.package);
            context.report_listed(PATTERN, node, line, message, place, 2, vec![pattern, used]);
        }
    }
}
