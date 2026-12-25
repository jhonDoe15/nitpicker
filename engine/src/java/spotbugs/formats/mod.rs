//! VA_FORMAT_STRING_USES_NEWLINE, the one pattern FormatStringChecker reports in a SpotBugs 4.9.8 run: the library
//! its argument checks need is not in the SpotBugs distribution, so the newline check is all that runs.
//!
//! A call of one of the JDK's printf-style methods (`String.format`, `String.formatted`, `PrintStream` and
//! `PrintWriter` `printf` and `format`, `Formatter.format`, each with and without a `Locale`), made on that very
//! class, whose format string holds a `\n`, is reported on the call's line, once per method around it, line,
//! called method and format string. SpotBugs only sees the format string and the array of arguments when:
//! - the format string is a value it knows: a constant, `intern()` or `toString()` of one, a local every path into
//!   which gives the same one (`locals`), or a field all whose stores give the same one (`fields`);
//! - the arguments array is made in the call: the arguments written out, or `new Object[...]` with a constant
//!   size or its elements written out, not an array from a variable or `null`;
//! - no other such call runs between the array and the call, as one inside its arguments does.
mod fields;
pub(super) mod locals;
mod sinks;

use super::{Context, place, returns};
use crate::engine::source::{ancestor, named_children, walk};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const NEWLINE: &str = "VA_FORMAT_STRING_USES_NEWLINE";
pub const PATTERNS: &[&str] = &[NEWLINE];

const STRING: &str = "java.lang.String";
const LOCALE: &str = "java.util.Locale";
const OBJECTS: &str = "java.lang.Object[]";

/// The format methods: the class the call is made on, the method and its erased parameters.
const METHODS: &[(&str, &str, &[&str])] = &[
    (STRING, "format", &[STRING, OBJECTS]),
    (STRING, "format", &[LOCALE, STRING, OBJECTS]),
    (STRING, "formatted", &[OBJECTS]),
    ("java.io.PrintStream", "printf", &[STRING, OBJECTS]),
    ("java.io.PrintStream", "printf", &[LOCALE, STRING, OBJECTS]),
    ("java.io.PrintStream", "format", &[STRING, OBJECTS]),
    ("java.io.PrintStream", "format", &[LOCALE, STRING, OBJECTS]),
    ("java.io.PrintWriter", "printf", &[STRING, OBJECTS]),
    ("java.io.PrintWriter", "printf", &[LOCALE, STRING, OBJECTS]),
    ("java.io.PrintWriter", "format", &[STRING, OBJECTS]),
    ("java.io.PrintWriter", "format", &[LOCALE, STRING, OBJECTS]),
    ("java.util.Formatter", "format", &[STRING, OBJECTS]),
    ("java.util.Formatter", "format", &[LOCALE, STRING, OBJECTS]),
];

/// The format method a call is, as SpotBugs names it: without a `java.lang.` package, parameters by simple name.
fn format_method(context: &Context, node: Node) -> Option<(String, usize)> {
    if node.kind() != "method_invocation" {
        return None;
    }
    let name = context.text(node.child_by_field_name("name")?);
    if !matches!(name, "format" | "printf" | "formatted") {
        return None;
    }
    let call = context.resolver.resolve_call(node)?;
    let on = returns::made_on(context, &call);
    let parameters = returns::jdk::parameters(&call.method.parameters);
    let (class, method, listed) = METHODS
        .iter()
        .find(|(class, method, listed)| *class == on && *method == name && listed.join(",") == parameters)?;
    let shown: Vec<&str> = listed
        .iter()
        .map(|kind| kind.rsplit('.').next().unwrap_or(kind))
        .collect();
    Some((
        format!(
            "{}.{method}({})",
            class.strip_prefix("java.lang.").unwrap_or(class),
            shown.join(", ")
        ),
        listed.len(),
    ))
}

/// The format string and the arguments after it, or `None` when SpotBugs does not see the arguments array made.
fn parts<'a>(context: &Context, node: Node<'a>, count: usize) -> Option<(Node<'a>, Vec<Node<'a>>)> {
    let arguments: Vec<Node> = named_children(node.child_by_field_name("arguments")?)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let (format, rest) = if count == 1 {
        (node.child_by_field_name("object")?, arguments)
    } else {
        let at = count - 2;
        (
            *arguments.get(at)?,
            arguments.get(at + 1..).map(<[Node]>::to_vec).unwrap_or_default(),
        )
    };
    if let [single] = rest.as_slice()
        && (unwrap(*single).kind() == "null_literal"
            || context
                .resolver
                .type_of(*single)
                .is_some_and(|kind| matches!(kind, Type::Array(_))))
    {
        return made_array(context, *single).then_some((format, rest));
    }
    Some((format, rest))
}

/// Whether an array passed as the arguments is made right there with a size SpotBugs knows.
fn made_array(context: &Context, given: Node) -> bool {
    let mut array = unwrap(given);
    while array.kind() == "cast_expression" {
        let Some(value) = array.child_by_field_name("value") else {
            return false;
        };
        array = unwrap(value);
    }
    if array.kind() != "array_creation_expression" {
        return false;
    }
    let sized: Vec<Node> = named_children(array)
        .into_iter()
        .filter(|part| part.kind() == "dimensions_expr")
        .collect();
    match sized.as_slice() {
        [] => true,
        [size] => size
            .named_child(0)
            .and_then(|size| context.resolver.constant_number(size))
            .is_some(),
        _ => false,
    }
}

/// Whether another format call runs inside the arguments, outside lambdas and class bodies.
fn nested_format(context: &Context, arguments: &[Node]) -> bool {
    arguments.iter().any(|argument| {
        let mut found = false;
        walk(*argument, |inner| {
            let deferred = ancestor(inner, &["lambda_expression", "class_body"])
                .is_some_and(|holder| holder.start_byte() >= argument.start_byte());
            found |= !deferred && format_method(context, inner).is_some();
        });
        found
    })
}

pub fn formats(context: &Context) {
    if !context.wants(PATTERNS) {
        return;
    }
    let mut flows: HashMap<usize, locals::Values> = HashMap::new();
    let mut seen = HashSet::new();
    let package = context.resolver.scope.package.clone();
    walk(context.file.tree.root_node(), |node| {
        let Some((shown, count)) = format_method(context, node) else {
            return;
        };
        let Some((format, rest)) = parts(context, node, count) else {
            return;
        };
        if nested_format(context, &rest) || (super::hardened() && sinks::into_file(context, node)) {
            return;
        }
        let Some(text) = locals::value(context, &mut flows, format).filter(|text| text.contains('\n')) else {
            return;
        };
        let Some(arguments) = node.child_by_field_name("arguments") else {
            return;
        };
        let line = context.line(arguments);
        for label in place::methods(context, node) {
            if !seen.insert((label.clone(), line, shown.clone(), text.clone())) {
                continue;
            }
            let message = format!("Format string should use %n rather than \\n in {label}");
            let place = format!("function:{shown}|{package}@{shown}");
            context.report_listed(NEWLINE, node, line, message, place, 2, vec![label]);
        }
    });
}
