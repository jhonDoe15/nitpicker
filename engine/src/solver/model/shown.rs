use super::Model;
use super::used::Read;
use crate::solver::formula::encode::Encoding;
use crate::solver::formula::vectors::Width;
use crate::solver::numbers::Rational;
use num_bigint::BigInt;
use num_traits::Signed;

const SHOWN_LEAVES: [&str; 5] = ["name", "member", "index", "call", "this"];

fn label(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("value:").or_else(|| id.strip_prefix("truth:"))?;
    let leaf = rest.strip_prefix('(').unwrap_or(rest);
    let ends_word = |after: &str| !after.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_');
    SHOWN_LEAVES
        .iter()
        .any(|kind| leaf.strip_prefix(kind).is_some_and(ends_word))
        .then_some(rest)
}

pub(super) fn real(value: &Rational) -> String {
    let magnitude = |number: &BigInt| format!("{}.0", number.abs());
    if value.is_integer() {
        let whole = magnitude(value.numerator());
        return if value.is_negative() {
            format!("-{whole}")
        } else {
            whole
        };
    }
    let fraction = format!(
        "(/ {} {})",
        magnitude(value.numerator()),
        magnitude(value.denominator())
    );
    if value.is_negative() {
        format!("(- {fraction})")
    } else {
        fraction
    }
}

fn number(encoding: &Encoding, value: &Rational) -> String {
    if encoding.options.integers && value.is_integer() {
        value.numerator().to_string()
    } else {
        real(value)
    }
}

fn vector(encoding: &Encoding, unknown: usize, width: Width, value: &Rational) -> String {
    let read = Width {
        bits: width.bits,
        signed: !encoding.unsigned.contains(&unknown),
    };
    read.wrapped(value.numerator()).to_string()
}

fn is_not_a_number(encoding: &Encoding, label: &str, read: &Read, model: &Model) -> bool {
    let holds = |kind: &str| {
        let flag = encoding
            .atoms
            .get(&format!("{kind}:{label}"))
            .filter(|flag| read.flags.contains(flag));
        flag.is_some_and(|flag| model.flags.get(*flag).copied().unwrap_or(false))
    };
    holds("not-a-number") && !holds("truth")
}

fn value_text(encoding: &Encoding, id: &str, index: usize, read: &Read, model: &Model) -> Option<String> {
    if id.starts_with("truth:") {
        return read
            .flags
            .contains(&index)
            .then(|| model.flags.get(index).copied().unwrap_or(false).to_string());
    }
    let value = model.numbers.get(index).filter(|_| read.numbers.contains(&index))?;
    Some(match encoding.vectors.get(id) {
        Some((unknown, width)) => vector(encoding, *unknown, *width, value),
        None => number(encoding, value),
    })
}

pub fn text(encoding: &Encoding, read: &Read, model: &Model) -> String {
    let mut shown: Vec<String> = encoding
        .atoms
        .iter()
        .filter_map(|(id, index)| {
            let label = label(id)?;
            if is_not_a_number(encoding, label, read, model) {
                return Some(format!("{label} = NaN"));
            }
            Some(format!("{label} = {}", value_text(encoding, id, *index, read, model)?))
        })
        .collect();
    shown.sort_by(|first, second| first.encode_utf16().cmp(second.encode_utf16()));
    shown.dedup();
    shown.join(", ")
}
