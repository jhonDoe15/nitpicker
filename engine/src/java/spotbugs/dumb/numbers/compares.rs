//! The comparisons of DumbMethods with a constant, measured on test code; each once per method and message, on
//! the line in effect at the comparison, the constant on either side unless said otherwise:
//! - INT_VACUOUS_COMPARISON: an `int` `<= MAX_VALUE`, `> MAX_VALUE`, `>= MIN_VALUE` or `< MIN_VALUE` of
//!   `Integer`; priority 2. `long` comparisons are not looked at.
//! - INT_BAD_COMPARISON_WITH_INT_VALUE: an `int` with a `long` constant outside the `int` range; priority 2 for
//!   2^31 and -2^31-1, else 1.
//! - INT_BAD_COMPARISON_WITH_SIGNED_BYTE: a signed byte with an `int` constant above 127 or below -128, or with
//!   127 by `>` or `<=`; priority 2 below -128, for 127, and for 128 by `>=` or `<`, else 1.
//! - INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE: a nonnegative value (by its type, or after a test that left it only
//!   nonnegative numbers) with a negative `int` constant (priority 1),
//!   or by `< 0` or `>= 0` with the 0 written second (priority 2).
//!
//! A constant is printed as `hexadecimal` says. The place of a bad comparison is the value's local variable, field
//! or called method, else the method; a local captured by an anonymous or local class is its `val$` field. An `int`
//! compared with a `long` constant names its local variable, else the method making the comparison, not a field or a
//! method it called for the value.
use super::super::super::Context;
use super::super::found::{Findings, Found};
use super::source::{Source, compared_source, placed};
use super::values::{nonnegative, operator, primitive, signed_byte, whole};
use crate::java::spotbugs::taint::lines::after;
use crate::java::types::expr::unwrap;
use crate::wording::mirrored_comparison;
use std::collections::HashSet;
use tree_sitter::Node;

pub const VACUOUS: &str = "INT_VACUOUS_COMPARISON";
pub const INT_VALUE: &str = "INT_BAD_COMPARISON_WITH_INT_VALUE";
pub const SIGNED_BYTE: &str = "INT_BAD_COMPARISON_WITH_SIGNED_BYTE";
pub const NONNEGATIVE: &str = "INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE";
pub const PATTERNS: &[&str] = &[VACUOUS, INT_VALUE, SIGNED_BYTE, NONNEGATIVE];

/// Whether SpotBugs prints a constant in hexadecimal, as measured: at most three different hexadecimal digits, not a
/// negative value starting `ff`, and for an `int` 65535 or a size of at least 131071.
fn hexadecimal(value: i64, long: bool) -> bool {
    let hex = if long {
        format!("{:x}", value as u64)
    } else {
        format!("{:x}", value as i32 as u32)
    };
    let mut digits: Vec<char> = hex.chars().collect();
    digits.sort_unstable();
    digits.dedup();
    let shown = digits.len() <= 3 && !(value < 0 && hex.starts_with("ff"));
    shown && (long || value == 0xffff || value.unsigned_abs() >= 0x1_ffff)
}

/// A `long` constant as SpotBugs prints it.
fn long_text(value: i64) -> String {
    if hexadecimal(value, true) {
        format!("0x{:x}L", value as u64)
    } else {
        format!("{value}L")
    }
}

/// An `int` constant as SpotBugs prints it.
pub fn int_text(value: i64) -> String {
    if hexadecimal(value, false) {
        format!("0x{:x}", value as i32 as u32)
    } else {
        value.to_string()
    }
}

fn byte_priority(operator: &str, constant: i64) -> Option<u8> {
    match (operator, constant) {
        (">" | "<=", 127) => Some(2),
        (">=" | "<", 128) => Some(2),
        (_, value) if value < -128 => Some(2),
        (_, value) if value > 127 => Some(1),
        _ => None,
    }
}

pub fn check<'a>(
    context: &Context<'a>,
    node: Node<'a>,
    label: &str,
    narrowed: &HashSet<usize>,
    found: &mut Findings<'a>,
) {
    if node.kind() != "binary_expression" || !context.wants(PATTERNS) {
        return;
    }
    let Some(comparison) = Comparison::of(context, node) else {
        return;
    };
    let mut add = |pattern, priority, problem: String, text: Option<String>| {
        let source = match compared_source(context, comparison.value) {
            Source::Call(_) | Source::Field(..) if pattern == INT_VALUE => Source::Other,
            other => other,
        };
        let place = (pattern != VACUOUS).then(|| placed(context, node, label, &source));
        found.add(Found {
            pattern,
            node,
            line: after(context, node),
            priority,
            message: format!("{problem} {label}"),
            place,
            arguments: text.into_iter().chain([label.to_string()]).collect(),
        });
    };
    if primitive(context, comparison.second) == Some("long") {
        if let Some(priority) = comparison.outside_int(context) {
            let text = long_text(comparison.constant);
            add(
                INT_VALUE,
                priority,
                format!("Bad comparison of int with {text} in"),
                Some(text),
            );
        }
        return;
    }
    if comparison.is_vacuous(context) {
        add(VACUOUS, 2, "Vacuous comparison of integer value".to_string(), None);
    }
    let Comparison { value, constant, .. } = comparison;
    if signed_byte(context, value, 0)
        && let Some(priority) = byte_priority(comparison.operator, constant)
    {
        let text = int_text(constant);
        let problem = format!("Bad comparison of signed byte with {text} in");
        add(SIGNED_BYTE, priority, problem, Some(text));
    } else if nonnegative(context, value, 0) || narrowed.contains(&node.id()) {
        let zero = constant == 0 && comparison.constant_last && matches!(comparison.operator, "<" | ">=");
        if constant < 0 || zero {
            let problem = format!("Bad comparison of nonnegative value with {constant} in");
            add(
                NONNEGATIVE,
                if zero { 2 } else { 1 },
                problem,
                Some(constant.to_string()),
            );
        }
    }
}

/// A comparison of a value with a constant.
struct Comparison<'a> {
    value: Node<'a>,
    constant: i64,
    /// The side that holds the constant.
    second: Node<'a>,
    constant_last: bool,
    /// As if the constant stood on the right.
    operator: &'a str,
}

impl<'a> Comparison<'a> {
    fn of(context: &Context<'a>, node: Node<'a>) -> Option<Self> {
        let written = operator(context, node);
        if !matches!(written, "==" | "!=" | "<" | "<=" | ">" | ">=") {
            return None;
        }
        let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
        match (whole(context, left), whole(context, right)) {
            (None, Some(constant)) => Some(Comparison {
                value: left,
                constant,
                second: right,
                constant_last: true,
                operator: written,
            }),
            (Some(constant), None) => Some(Comparison {
                value: right,
                constant,
                second: left,
                constant_last: false,
                operator: mirrored_comparison(written),
            }),
            _ => None,
        }
    }

    /// The priority of comparing an `int` with a `long` no `int` holds.
    fn outside_int(&self, context: &Context) -> Option<u8> {
        let value = unwrap(self.value);
        let widened = value.kind() == "cast_expression"
            && value
                .child_by_field_name("value")
                .is_some_and(|inner| is_narrow(context, inner));
        let int = matches!(primitive(context, self.value), Some("int" | "short" | "char"));
        if !(int || widened) || i32::try_from(self.constant).is_ok() {
            return None;
        }
        let nearest = self.constant == 1 << 31 || self.constant == -(1 << 31) - 1;
        Some(if nearest { 2 } else { 1 })
    }

    /// Whether every or no `int` passes.
    fn is_vacuous(&self, context: &Context) -> bool {
        let max = self.constant == i64::from(i32::MAX) && matches!(self.operator, "<=" | ">");
        let min = self.constant == i64::from(i32::MIN) && matches!(self.operator, ">=" | "<");
        (max || min) && is_narrow(context, self.value)
    }
}

fn is_narrow(context: &Context, node: Node) -> bool {
    matches!(primitive(context, node), Some("int" | "short" | "char" | "byte"))
}
