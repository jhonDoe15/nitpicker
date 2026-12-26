//! A class that compares or subtracts readings of the system clock is timing something itself: a fixed test clock
//! would stop its elapsed times and deadlines from moving, so none of its clock reads is reported. Moving a reading
//! by a span that is plainly a length of time, as a cutoff does, is not timing.
use crate::engine::source::{SourceFile, children, walk};
use crate::java::types::expr::Receiver;
use crate::java::types::scope::Resolver;
use std::collections::HashSet;
use tree_sitter::Node;

const OPERATORS: &[&str] = &["-", "+", "<", ">", "<=", ">=", "==", "!="];
const COMBINING_CALLS: &[&str] = &[
    "addExact",
    "subtractExact",
    "max",
    "min",
    "compare",
    "compareTo",
    "after",
    "before",
    "between",
];
const SPAN_CALLS: &[&str] = &["toMillis", "toNanos", "toSeconds", "toMicros", "getSeconds"];

fn text_of_field<'f>(file: &'f SourceFile, node: Node, field: &str) -> &'f str {
    node.child_by_field_name(field)
        .map_or_default(|part| file.text_of(part))
}

fn named(node: Node) -> Vec<Node> {
    children(node)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
        .collect()
}

fn is_read(file: &SourceFile, resolver: &Resolver, node: Node) -> bool {
    match node.kind() {
        "method_invocation" => {
            text_of_field(file, node, "name") == "currentTimeMillis"
                && node.child_by_field_name("object").is_some_and(|object| {
                    matches!(
                        resolver.receiver(object),
                        Some(Receiver::Static(class)) if class == "java.lang.System"
                    )
                })
        }
        "object_creation_expression" => {
            text_of_field(file, node, "type").ends_with("Date")
                && node
                    .child_by_field_name("arguments")
                    .is_some_and(|list| named(list).is_empty())
        }
        _ => false,
    }
}

/// The name a declarator or assignment keeps a value in, with that value.
fn kept<'t, 'f>(file: &'f SourceFile, node: Node<'t>) -> Option<(&'f str, Node<'t>)> {
    let (name, value) = match node.kind() {
        "variable_declarator" => (node.child_by_field_name("name")?, node.child_by_field_name("value")?),
        "assignment_expression" => {
            let left = node.child_by_field_name("left")?;
            (
                left.child_by_field_name("field").unwrap_or(left),
                node.child_by_field_name("right")?,
            )
        }
        _ => return None,
    };
    Some((file.text_of(name), value))
}

#[derive(Default)]
struct Times<'f> {
    /// Names that hold a reading as it was taken.
    readings: HashSet<&'f str>,
    /// Methods of the class that return a reading.
    readers: HashSet<&'f str>,
    spans: HashSet<&'f str>,
}

impl<'f> Times<'f> {
    fn of(file: &'f SourceFile, resolver: &Resolver, body: Node) -> Times<'f> {
        let mut times = Times::default();
        walk(body, |node| {
            if let Some((name, value)) = kept(file, node) {
                if is_read(file, resolver, value) {
                    times.readings.insert(name);
                } else if times.is_span(file, value) {
                    times.spans.insert(name);
                }
            }
            if node.kind() != "return_statement"
                || !named(node).first().is_some_and(|value| is_read(file, resolver, *value))
            {
                return;
            }
            let mut at = node;
            while let Some(up) = crate::engine::source::parent(at) {
                if up.kind() == "method_declaration" {
                    times.readers.insert(text_of_field(file, up, "name"));
                    break;
                }
                at = up;
            }
        });
        times
    }

    fn is_span(&self, file: &SourceFile, node: Node) -> bool {
        match node.kind() {
            kind if kind.ends_with("_literal") => true,
            "identifier" | "field_access" => {
                let name = file.text_of(node).rsplit('.').next().unwrap_or_default();
                self.spans.contains(name)
                    || name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            }
            "method_invocation" => SPAN_CALLS.contains(&text_of_field(file, node, "name")),
            "binary_expression" | "parenthesized_expression" | "unary_expression" | "cast_expression" => {
                let mut parts = named(node);
                if node.kind() == "cast_expression" {
                    parts = node.child_by_field_name("value").into_iter().collect();
                }
                !parts.is_empty() && parts.iter().all(|part| self.is_span(file, *part))
            }
            _ => false,
        }
    }

    fn holds(&self, file: &SourceFile, resolver: &Resolver, node: Node) -> bool {
        let mut found = false;
        walk(node, |part| {
            found |= is_read(file, resolver, part)
                || part.kind() == "identifier" && self.readings.contains(file.text_of(part))
                || part.kind() == "method_invocation" && self.readers.contains(text_of_field(file, part, "name"));
        });
        found
    }
}

/// Whether the class combines a reading with anything but a span of time.
pub fn measures(file: &SourceFile, resolver: &Resolver, body: Node) -> bool {
    let times = Times::of(file, resolver, body);
    let mut found = false;
    walk(body, |node| {
        let operands: Vec<Node> = match node.kind() {
            "binary_expression" if OPERATORS.contains(&text_of_field(file, node, "operator")) => ["left", "right"]
                .iter()
                .filter_map(|side| node.child_by_field_name(side))
                .collect(),
            "method_invocation" if COMBINING_CALLS.contains(&text_of_field(file, node, "name")) => {
                let object = node
                    .child_by_field_name("object")
                    .filter(|object| times.holds(file, resolver, *object));
                object
                    .into_iter()
                    .chain(node.child_by_field_name("arguments").map_or_default(named))
                    .collect()
            }
            _ => return,
        };
        let readings = operands
            .iter()
            .filter(|part| times.holds(file, resolver, **part))
            .count();
        let spans = operands
            .iter()
            .filter(|part| !times.holds(file, resolver, **part) && times.is_span(file, **part))
            .count();
        found |= readings > 0 && readings + spans < operands.len() || readings > 1;
    });
    found
}
