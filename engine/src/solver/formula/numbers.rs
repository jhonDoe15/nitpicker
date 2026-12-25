//! `shared/logic/encoding/numbers.mts`: which literals are exact numbers and which nodes are whole-valued.
use crate::typescript::rules::logic_terms::{Term, ValueModel};

const LARGEST_SAFE: &str = "9007199254740991";

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_integer_text(text: &str) -> bool {
    digits(text.strip_prefix('-').unwrap_or(text))
}

fn is_decimal_text(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    match unsigned.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(unsigned),
    }
}

fn is_safe(text: &str) -> bool {
    let magnitude = text.strip_prefix('-').unwrap_or(text).trim_start_matches('0');
    magnitude.len() < LARGEST_SAFE.len() || (magnitude.len() == LARGEST_SAFE.len() && magnitude <= LARGEST_SAFE)
}

pub fn is_integer_literal(node: &Term) -> bool {
    node.kind == "literal" && node.value().is_some_and(|text| is_integer_text(text) && is_safe(text))
}

pub fn is_exact_number(node: &Term) -> bool {
    node.value()
        .is_some_and(|text| is_decimal_text(text) && (!is_integer_text(text) || is_integer_literal(node)))
}

pub fn is_arithmetic_operator(node: &Term) -> bool {
    (node.kind == "unary" && node.value() == Some("-"))
        || (node.kind == "binary" && matches!(node.value(), Some("+" | "-" | "*")))
}

pub struct Bounds {
    pub whole: bool,
    pub number: bool,
    pub least: Option<i64>,
    pub below: Option<i64>,
    pub never_negative: bool,
}

/// `boundedModelOf`: the value models that say something about the number itself.
pub fn bounds_of(node: &Term) -> Option<Bounds> {
    let plain = Bounds {
        whole: false,
        number: false,
        least: None,
        below: None,
        never_negative: false,
    };
    match node.model? {
        ValueModel::Size => Some(Bounds {
            whole: true,
            least: Some(0),
            ..plain
        }),
        ValueModel::Index => Some(Bounds {
            whole: true,
            least: Some(-1),
            ..plain
        }),
        ValueModel::Absolute => Some(Bounds {
            never_negative: true,
            ..plain
        }),
        ValueModel::Random => Some(Bounds {
            number: true,
            least: Some(0),
            below: Some(1),
            ..plain
        }),
        ValueModel::Stable => None,
    }
}

pub fn is_integral(node: &Term, children: &[bool]) -> bool {
    if is_integer_literal(node)
        || node.integer
        || node.bits.is_some()
        || bounds_of(node).is_some_and(|bounds| bounds.whole)
    {
        return true;
    }
    if node.kind == "conditional" {
        return children.get(1) == Some(&true) && children.get(2) == Some(&true);
    }
    is_arithmetic_operator(node) && children.iter().all(|whole| *whole)
}
