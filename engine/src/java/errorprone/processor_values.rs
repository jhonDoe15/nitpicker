//! The part of the class-file audit that reads what a processor could change without touching a member's name, type or
//! access: annotation element values (and how often a repeated annotation is written), parameter annotations, type-use
//! annotations, `transient`, `throws` clauses and constant values. The source side is read from the syntax tree, since
//! the type index keeps names only; a value the engine cannot fold (a constant expression, a text block) is left out
//! of the comparison, so a difference is only reported where both sides are known.
use super::processor_audit::parameter_nodes;
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::helpers::{has_modifier, modifiers};
use crate::java::types::compiled::{Annotation, CompiledMethod, Value};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

/// An element value as the source writes it, as far as the engine reads it.
#[derive(Debug)]
enum Lit {
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    /// A class literal's type as written.
    Class(String),
    /// A constant or an enum constant as written: its last identifier.
    Name(String),
    Array(Vec<Lit>),
    Annotation(Written),
    Unknown,
}

/// An annotation as written, with the element values it lists.
#[derive(Debug)]
struct Written {
    name: String,
    elements: Vec<(String, Lit)>,
}

/// Whether a written annotation name is the class-file one: the same name, or the class file's ends with it.
pub fn names_match(written: &str, compiled: &str) -> bool {
    let compiled = compiled.replace('$', ".");
    written == compiled || compiled.ends_with(&format!(".{written}"))
}

/// The annotation nodes a declaration's modifiers carry (and, for a method, the ones after its type parameters).
pub fn annotation_nodes<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    let mut found: Vec<Node<'t>> = modifiers(declaration)
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(is_annotation)
        .collect();
    if declaration.kind() == "method_declaration" {
        found.extend(named_children(declaration).into_iter().filter(is_annotation));
    }
    found
}

fn is_annotation(node: &Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

/// The first annotation among `nodes` whose element values differ from the class file's, or whose repeated form
/// holds another number of annotations, as `annotation Name value` or `annotation Name count`.
pub fn value_difference(file: &SourceFile, nodes: &[Node], compiled: &[Annotation]) -> Option<String> {
    let written: Vec<Written> = nodes
        .iter()
        .filter_map(|node| written_annotation(file, *node))
        .collect();
    let mut used = vec![false; compiled.len()];
    let mut unmatched: Vec<&Written> = Vec::new();
    for annotation in &written {
        let at = compiled
            .iter()
            .enumerate()
            .position(|(at, found)| !used[at] && names_match(&annotation.name, &found.name));
        match at {
            Some(at) => {
                used[at] = true;
                if !same_annotation(annotation, &compiled[at]) {
                    return Some(format!("annotation {} value", compiled[at].name));
                }
            }
            None => unmatched.push(annotation),
        }
    }
    // Repeated annotations javac wrapped in their container: `@Rep("a") @Rep("b")` is `@Reps({@Rep("a"), @Rep("b")})`.
    for container in compiled
        .iter()
        .zip(&used)
        .filter(|(_, used)| !**used)
        .map(|(container, _)| container)
    {
        let Some(Value::Array(items)) = container
            .elements
            .iter()
            .find(|(name, _)| name == "value")
            .map(|(_, value)| value)
        else {
            continue;
        };
        let Some(Value::Annotation(first)) = items.first() else {
            continue;
        };
        let own: Vec<&&Written> = unmatched
            .iter()
            .filter(|annotation| names_match(&annotation.name, &first.name))
            .collect();
        if own.is_empty() {
            continue;
        }
        if own.len() != items.len() {
            return Some(format!("annotation {} count", first.name));
        }
        for (annotation, item) in own.iter().zip(items) {
            if let Value::Annotation(item) = item {
                if !same_annotation(annotation, item) {
                    return Some(format!("annotation {} value", item.name));
                }
            }
        }
    }
    None
}

/// Every element the source lists is in the class file with the same value, and the class file lists no other.
fn same_annotation(written: &Written, compiled: &Annotation) -> bool {
    written.elements.iter().all(|(name, lit)| {
        compiled
            .elements
            .iter()
            .find(|(found, _)| found == name)
            .is_some_and(|(_, value)| agrees(lit, value))
    }) && compiled
        .elements
        .iter()
        .all(|(name, _)| written.elements.iter().any(|(found, _)| found == name))
}

/// Whether a written value and a class-file value are the same, or the written one is out of the engine's reach.
fn agrees(lit: &Lit, value: &Value) -> bool {
    match (lit, value) {
        (Lit::Unknown, _) => true,
        (Lit::Array(items), Value::Array(values)) => {
            items.len() == values.len() && items.iter().zip(values).all(|(item, found)| agrees(item, found))
        }
        (Lit::Array(_), _) => false,
        // A single value written for an array element.
        (_, Value::Array(values)) => values.len() == 1 && agrees(lit, &values[0]),
        (Lit::Text(text), Value::Text(found)) => text == found,
        (Lit::Int(number), Value::Int(found)) => number == found,
        (Lit::Int(number), Value::Float(found)) => *number as f64 == *found,
        (Lit::Float(number), Value::Float(found)) => number == found,
        (Lit::Bool(flag), Value::Boolean(found)) => flag == found,
        (Lit::Bool(flag), Value::Int(found)) => i64::from(*flag) == *found,
        (Lit::Class(written), Value::Class(found)) => {
            written.split_whitespace().collect::<String>() == *found
                || found.replace('$', ".").ends_with(&format!(".{written}"))
        }
        (Lit::Name(name), Value::Enum(_, constant)) => name == constant,
        (Lit::Name(_), Value::Text(_) | Value::Int(_) | Value::Float(_) | Value::Boolean(_)) => true,
        (Lit::Annotation(written), Value::Annotation(found)) => {
            names_match(&written.name, &found.name) && same_annotation(written, found)
        }
        _ => false,
    }
}

fn written_annotation(file: &SourceFile, node: Node) -> Option<Written> {
    let name: String = file
        .text_of(node.child_by_field_name("name")?)
        .split_whitespace()
        .collect();
    let mut elements = Vec::new();
    let listed = node.child_by_field_name("arguments").map(children).unwrap_or_default();
    for part in listed
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
    {
        if part.kind() == "element_value_pair" {
            let (Some(key), Some(value)) = (part.child_by_field_name("key"), part.child_by_field_name("value")) else {
                continue;
            };
            elements.push((file.text_of(key).to_string(), literal(file, value)));
        } else {
            elements.push(("value".to_string(), literal(file, part)));
        }
    }
    Some(Written { name, elements })
}

fn literal(file: &SourceFile, node: Node) -> Lit {
    let node = unwrap(node);
    let text = file.text_of(node);
    match node.kind() {
        "string_literal" => string_value(text).map_or(Lit::Unknown, Lit::Text),
        "character_literal" => {
            let letters = string_value(&format!("\"{}\"", text.trim_matches('\'')));
            letters
                .and_then(|letters| letters.chars().next().filter(|_| letters.chars().count() == 1))
                .map_or(Lit::Unknown, |letter| Lit::Int(i64::from(u32::from(letter))))
        }
        "true" => Lit::Bool(true),
        "false" => Lit::Bool(false),
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
            integer(text).map_or(Lit::Unknown, Lit::Int)
        }
        "decimal_floating_point_literal" => float(text).map_or(Lit::Unknown, Lit::Float),
        "unary_expression" => match (
            node.child_by_field_name("operator")
                .map(|operator| file.text_of(operator)),
            node.child_by_field_name("operand")
                .map(|operand| literal(file, operand)),
        ) {
            (Some("-"), Some(Lit::Int(number))) => Lit::Int(number.wrapping_neg()),
            (Some("-"), Some(Lit::Float(number))) => Lit::Float(-number),
            (Some("+"), Some(number @ (Lit::Int(_) | Lit::Float(_)))) => number,
            _ => Lit::Unknown,
        },
        "class_literal" => node.named_child(0).map_or(Lit::Unknown, |kind| {
            Lit::Class(file.text_of(kind).split_whitespace().collect())
        }),
        "identifier" => Lit::Name(text.to_string()),
        "field_access" => node
            .child_by_field_name("field")
            .map_or(Lit::Unknown, |field| Lit::Name(file.text_of(field).to_string())),
        "element_value_array_initializer" => Lit::Array(
            named_children(node)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .map(|part| literal(file, part))
                .collect(),
        ),
        "annotation" | "marker_annotation" => written_annotation(file, node).map_or(Lit::Unknown, Lit::Annotation),
        _ => Lit::Unknown,
    }
}

/// The value of a string literal's text, quotes included; none for a text block or an escape it does not read.
fn string_value(text: &str) -> Option<String> {
    let inner = text
        .strip_prefix('"')?
        .strip_suffix('"')
        .filter(|_| !text.starts_with("\"\"\""))?;
    let mut units: Vec<u16> = Vec::new();
    let mut letters = inner.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            units.extend(letter.encode_utf16(&mut [0; 2]).iter());
            continue;
        }
        let code: u32 = match letters.next()? {
            'n' => 10,
            't' => 9,
            'r' => 13,
            'b' => 8,
            'f' => 12,
            's' => 32,
            '"' => 34,
            '\'' => 39,
            '\\' => 92,
            'u' => {
                while letters.next_if_eq(&'u').is_some() {}
                let digits: String = (0..4).filter_map(|_| letters.next()).collect();
                u32::from_str_radix(&digits, 16).ok().filter(|_| digits.len() == 4)?
            }
            first @ '0'..='7' => {
                let mut value = first.to_digit(8)?;
                let limit = if first <= '3' { 2 } else { 1 };
                for _ in 0..limit {
                    match letters.next_if(|next| next.is_digit(8)) {
                        Some(next) => value = value * 8 + next.to_digit(8)?,
                        None => break,
                    }
                }
                value
            }
            _ => return None,
        };
        units.push(u16::try_from(code).ok()?);
    }
    Some(String::from_utf16_lossy(&units))
}

/// An integer literal's value as the compiler reads it: `int` ones wrap into 32 bits, `long` ones into 64.
fn integer(text: &str) -> Option<i64> {
    let digits = text.replace('_', "");
    let long = digits.ends_with(['l', 'L']);
    let digits = digits.trim_end_matches(['l', 'L']);
    let (radix, body) = match digits.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => (16, &digits[2..]),
        Some("0b") => (2, &digits[2..]),
        _ if digits.len() > 1 && digits.starts_with('0') => (8, &digits[1..]),
        _ => (10, digits),
    };
    let value = u64::from_str_radix(body, radix).ok()?;
    if long || radix == 10 {
        return Some(value as i64);
    }
    // A hex, octal or binary `int` may use all 32 bits: `0xFFFFFFFF` is -1.
    u32::try_from(value).ok().map(|bits| i64::from(bits as i32))
}

fn float(text: &str) -> Option<f64> {
    let digits = text.replace('_', "");
    match digits.chars().last()? {
        'f' | 'F' => digits[..digits.len() - 1].parse::<f32>().ok().map(f64::from),
        'd' | 'D' => digits[..digits.len() - 1].parse().ok(),
        _ => digits.parse().ok(),
    }
}

/// The first class-file annotation of a parameter or a member that the source does not account for, as the name.
/// `written` is what the source lists, `compiled` what the class file does; each written one accounts for one.
pub fn surplus(written: &[String], compiled: &[String]) -> Option<String> {
    let mut left: Vec<&String> = written.iter().collect();
    for name in compiled {
        let at = left.iter().position(|found| names_match(found, name));
        match at {
            Some(at) => {
                left.remove(at);
            }
            None => return Some(name.replace('$', ".")),
        }
    }
    None
}

/// The first type annotation of the class file that the declaration's header does not write: its modifiers, type, type
/// parameters, parameters and `throws`, with the nodes in `body` left out, since a type annotation may sit in any of
/// them. The grammar drops an annotation it cannot place (`String @A ... rest`), so one whose simple name appears
/// (or whole name) after an `@` in the header text counts as written.
pub fn type_surplus(file: &SourceFile, declaration: Node, body: &[Node], compiled: &[String]) -> Option<String> {
    let mut names = Vec::new();
    collect(file, declaration, body, &mut names);
    let extra = surplus(&names, compiled)?;
    let end = body
        .iter()
        .map(|node| node.start_byte())
        .min()
        .unwrap_or(declaration.end_byte())
        .max(declaration.start_byte());
    let header = &file.text_of(declaration)[..end - declaration.start_byte()];
    let simple = extra.rsplit('.').next().unwrap_or(&extra);
    (!header.contains(&format!("@{simple}")) && !header.contains(&format!("@{extra}"))).then_some(extra)
}

fn collect(file: &SourceFile, node: Node, body: &[Node], names: &mut Vec<String>) {
    if body.iter().any(|skipped| skipped.id() == node.id()) {
        return;
    }
    if is_annotation(&node) {
        names.extend(
            node.child_by_field_name("name")
                .map(|name| file.text_of(name).split_whitespace().collect::<String>()),
        );
        return;
    }
    for part in children(node) {
        collect(file, part, body, names);
    }
}

/// The first parameter of a method whose annotations differ from the class file's: one the source lacks, one it writes
/// that javac dropped (`dropped`, given by the caller since it needs the index), or one with another value.
pub fn parameter_difference(
    file: &SourceFile,
    declaration: Node,
    method: &CompiledMethod,
    written: &[Vec<String>],
    dropped: impl Fn(&[String], &[String]) -> Option<String>,
) -> Option<String> {
    let parameters = parameter_nodes(file, declaration);
    let count = parameters.len();
    if written.len() != count {
        return None;
    }
    for (at, parameter) in parameters.into_iter().enumerate() {
        // An attribute may list fewer parameters than the method has (javac leaves out the synthetic ones): it counts from the end.
        let mut found: Vec<&Annotation> = Vec::new();
        for attribute in &method.parameter_attributes {
            if let Some(held) = (at + attribute.len())
                .checked_sub(count)
                .and_then(|from| attribute.get(from))
            {
                found.extend(held);
            }
        }
        let names: Vec<String> = found.iter().map(|annotation| annotation.name.clone()).collect();
        if let Some(extra) = surplus(&written[at], &names) {
            return Some(format!("parameter {at} annotation {extra}"));
        }
        let held: Vec<String> = names.iter().chain(&method.type_annotations).cloned().collect();
        if let Some(gone) = dropped(&written[at], &held) {
            return Some(format!("parameter {at} annotation {gone} dropped"));
        }
        let compiled: Vec<Annotation> = found.into_iter().cloned().collect();
        if let Some(what) = value_difference(file, &annotation_nodes(parameter), &compiled) {
            return Some(format!("parameter {at} {what}"));
        }
    }
    None
}

/// Whether the `throws` clause the index read from the source lists other classes than the `Exceptions` attribute.
/// A type variable stands for its bound, which the class file gives; only the count is compared for it.
pub fn throws_differ(source: &[Type], compiled: &[String]) -> bool {
    source.len() != compiled.len()
        || source.iter().zip(compiled).any(|(written, found)| match written {
            Type::Class(name, _) => name != "?" && !names_match(name, found),
            _ => false,
        })
}

/// The expected `ConstantValue` of a field: a literal initializer of a `final` field (or an interface's) of a primitive
/// or `String` type. None where the compiler would write none, or where the engine cannot fold the initializer.
pub fn constant_difference(
    file: &SourceFile,
    declaration: Node,
    declarator: Node,
    descriptor: &str,
    value: Option<&Value>,
    in_interface: bool,
) -> bool {
    let fixed = in_interface || has_modifier(declaration, "final");
    let simple = descriptor.len() == 1 && !matches!(descriptor, "[" | "V") || descriptor == "Ljava/lang/String;";
    let Some(initial) = declarator.child_by_field_name("value").filter(|_| fixed && simple) else {
        return false;
    };
    match literal(file, initial) {
        Lit::Unknown | Lit::Name(_) | Lit::Array(_) | Lit::Class(_) | Lit::Annotation(_) => false,
        lit => value.is_none_or(|found| !agrees(&lit, found)),
    }
}
