//! Checkstyle MagicNumber as nitpicker configures it:
//! ignoreHashCodeMethod, ignoreAnnotation, default ignoreNumbers (-1, 0, 1, 2), waiver tokens and bit layouts.
use super::helpers::{has_modifier, in_interface_or_annotation, report};
use crate::engine::source::Up;
use crate::engine::source::{SourceFile, climb, walk};
use crate::engine::{FileRule, finding::Finding};
use crate::java::fields::Fields;
use regex::Regex;
use std::collections::HashMap;
use tree_sitter::Node;

pub struct MagicNumber;

const LITERALS: &[&str] = &[
    "decimal_integer_literal",
    "hex_integer_literal",
    "octal_integer_literal",
    "binary_integer_literal",
    "decimal_floating_point_literal",
    "hex_floating_point_literal",
];
const WAIVED_BINARY: &[&str] = &[
    "*", "+", "-", "/", "%", ">>", ">>>", "<<", "^", "|", "&", "==", "!=", ">=", ">", "<=", "<",
];

fn value(text: &str) -> Option<f64> {
    let cleaned: String = text.chars().filter(|c| *c != '_').collect::<String>().to_lowercase();
    let integer = |digits: &str, radix: u32| {
        let long = digits.ends_with('l');
        let parsed = u64::from_str_radix(digits.trim_end_matches('l'), radix).ok()?;
        Some(if long {
            parsed as i64 as f64
        } else {
            f64::from(parsed as u32 as i32)
        })
    };
    if let Some(hex) = cleaned.strip_prefix("0x") {
        if hex.contains('p') || hex.contains('.') {
            return None;
        }
        return integer(hex, 16);
    }
    if let Some(binary) = cleaned.strip_prefix("0b") {
        return integer(binary, 2);
    }
    let floating = cleaned.contains('.') || cleaned.contains('e') || cleaned.ends_with('f') || cleaned.ends_with('d');
    if floating {
        return cleaned.trim_end_matches(['f', 'd']).parse().ok();
    }
    if cleaned.len() > 1
        && cleaned.starts_with('0')
        && cleaned.trim_end_matches('l').chars().all(|c| c.is_ascii_digit())
    {
        return integer(&cleaned, 8);
    }
    integer(&cleaned, 10)
}

fn unary_sign<'t>(file: &SourceFile, literal: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    let parent = literal.up()?;
    if parent.kind() != "unary_expression" {
        return None;
    }
    match file.text_of(parent.field("operator")?) {
        "-" => Some((parent, "-")),
        "+" => Some((parent, "+")),
        _ => None,
    }
}

fn ignored(file: &SourceFile, literal: Node) -> bool {
    let Some(mut number) = value(file.text_of(literal)) else {
        return false;
    };
    if matches!(unary_sign(file, literal), Some((_, "-"))) {
        if number == 0.0 {
            return false;
        }
        number = -number;
    }
    [-1.0, 0.0, 1.0, 2.0].contains(&number)
}

/// A shift by whole bytes, or a hex mask of whole bytes, is the bit layout itself. Mirrors the suppressions beside
/// MagicNumber in `rules/checkstyle-main.xml`.
fn bit_layout(file: &SourceFile, literal: Node) -> bool {
    let mut operand = literal;
    while let Some(group) = operand
        .up()
        .filter(|parent| parent.kind() == "parenthesized_expression")
    {
        operand = group;
    }
    let Some(parent) = operand.up().filter(|parent| parent.kind() == "binary_expression") else {
        return false;
    };
    let text = file.text_of(literal);
    match parent.field("operator").map(|operator| file.text_of(operator)) {
        Some("<<" | ">>" | ">>>") => parent.field("right") == Some(literal) && BYTE_SHIFTS.contains(&text),
        Some("&" | "|") => byte_mask().is_match(text),
        _ => false,
    }
}

const BYTE_SHIFTS: &[&str] = &["8", "16", "24", "32", "40", "48", "56"];

fn byte_mask() -> &'static Regex {
    static MASK: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    MASK.get_or_init(|| Regex::new("^0[xX](7[fF]|80|(00_?)*[fF]{2}(_?([fF]{2}|00))*)[lL]?$").expect("mask"))
}

fn in_hash_code<'t>(file: &SourceFile, memo: &mut Memo<'t, bool>, literal: Node<'t>) -> bool {
    climb(memo, literal, |node| match node.up() {
        None => Ok(false),
        Some(method) if method.kind() == "method_declaration" => {
            let name = method.field("name").map(|n| file.text_of(n));
            let empty = method.field("parameters").is_some_and(|p| p.named_child_count() == 0);
            Ok(name == Some("hashCode") && empty)
        }
        Some(parent) => Err(parent),
    })
}

fn in_annotation<'t>(memo: &mut Memo<'t, bool>, literal: Node<'t>) -> bool {
    climb(memo, literal, |node| match node.up() {
        None => Ok(false),
        Some(parent) if matches!(parent.kind(), "annotation" | "annotation_type_element_declaration") => Ok(true),
        Some(parent) => Err(parent),
    })
}

/// Whether stepping from `child` up to `parent` crosses a Checkstyle token outside the waiver list.
fn waived_step(file: &SourceFile, child: Node, parent: Node) -> bool {
    match parent.kind() {
        "parenthesized_expression"
        | "argument_list"
        | "array_initializer"
        | "cast_expression"
        | "ternary_expression"
        | "variable_declarator"
        | "enum_constant" => true,
        "object_creation_expression" => child.kind() != "class_body",
        "array_creation_expression" => parent.field("value") == Some(child),
        "method_invocation" => parent.field("object") != Some(child),
        "assignment_expression" => parent.field("operator").is_some_and(|op| file.text_of(op) == "="),
        "binary_expression" => parent
            .field("operator")
            .is_some_and(|op| WAIVED_BINARY.contains(&file.text_of(op))),
        "unary_expression" => parent
            .field("operator")
            .is_some_and(|op| matches!(file.text_of(op), "-" | "+" | "~")),
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum Holder {
    None,
    Constant,
    Magic,
}

type Memo<'t, T> = HashMap<Node<'t>, T>;

/// What holds a literal, climbing from each node with whether every step so far crossed only waived tokens.
fn holder<'t>(file: &SourceFile, memo: &mut HashMap<(Node<'t>, bool), Holder>, literal: Node<'t>) -> Holder {
    climb(memo, (literal, true), |(child, waived)| {
        let Some(parent) = child.up() else {
            return Ok(Holder::None);
        };
        match parent.kind() {
            "enum_constant" => Ok(if waived { Holder::Constant } else { Holder::Magic }),
            "field_declaration" | "constant_declaration" | "local_variable_declaration" => {
                if child.kind() != "variable_declarator" {
                    return Ok(Holder::None);
                }
                let constant = in_interface_or_annotation(parent) || has_modifier(parent, "final");
                Ok(match (constant, waived) {
                    (false, _) => Holder::None,
                    (true, true) => Holder::Constant,
                    (true, false) => Holder::Magic,
                })
            }
            _ => Err((parent, waived && waived_step(file, child, parent))),
        }
    })
}

impl FileRule for MagicNumber {
    fn id(&self) -> &'static str {
        "MagicNumber"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let (mut annotations, mut hash_codes, mut holders) = (HashMap::new(), HashMap::new(), HashMap::new());
        walk(file.tree.root_node(), |node| {
            let skipped = !LITERALS.contains(&node.kind()) || ignored(file, node) || bit_layout(file, node);
            if skipped || in_annotation(&mut annotations, node) || in_hash_code(file, &mut hash_codes, node) {
                return;
            }
            if matches!(holder(file, &mut holders, node), Holder::Constant) {
                return;
            }
            let (at, sign) = unary_sign(file, node).unwrap_or((node, ""));
            let message = format!(
                "'{sign}{}' is a magic number. Name it as a private static final constant.",
                file.text_of(node)
            );
            report(out, file, at, self.id(), message);
        });
    }
}
