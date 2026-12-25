//! `shared/logic/encoding/constants.mts`: arithmetic on number literals, folded when floats give its exact value.
use super::numbers::is_exact_number;
use crate::solver::numbers::Rational;
use crate::typescript::rules::logic_terms::Term;

/// Outside these sizes JavaScript writes a number with an exponent, which is not read as an exact number.
const LEAST_WRITTEN: f64 = 1e-6;
const MOST_WRITTEN: f64 = 1e21;

fn operands<'a>(node: &Term, children: &[&'a Term]) -> Option<(&'a str, &'a str)> {
    if node.bits.is_some() || children.iter().any(|child| child.bits.is_some()) {
        return None;
    }
    let literal = |child: &&'a Term| {
        Some(*child)
            .filter(|child| child.kind == "literal" && is_exact_number(child))?
            .value()
    };
    match (node.kind, children) {
        ("unary", [operand]) if node.value() == Some("-") => Some(("0", literal(operand)?)),
        ("binary", [left, right]) => Some((literal(left)?, literal(right)?)),
        _ => None,
    }
}

fn rounded(node: &Term, (left, right): (&str, &str)) -> Option<f64> {
    let (left, right): (f64, f64) = (left.parse().ok()?, right.parse().ok()?);
    Some(match node.value()? {
        "+" => left + right,
        "-" => left - right,
        "*" => left * right,
        "/" => left / right,
        "%" => left % right,
        _ => return None,
    })
}

fn exact(node: &Term, (left, right): (&str, &str)) -> Option<Rational> {
    let (left, right) = (Rational::of_decimal(left)?, Rational::of_decimal(right)?);
    Some(match node.value()? {
        "+" => left.add(&right),
        "-" => left.sub(&right),
        "*" => left.mul(&right),
        _ => return None,
    })
}

fn is_single(value: f64) -> bool {
    f64::from(value as f32) == value
}

/// Whether the node is arithmetic on number literals that cannot give NaN.
pub fn is_finite_constant(node: &Term, children: &[&Term]) -> bool {
    operands(node, children)
        .and_then(|texts| rounded(node, texts))
        .is_some_and(f64::is_finite)
}

/// The literal that arithmetic on two literals gives, unless floats round it on the way.
pub fn folded(node: &Term, children: &[&Term]) -> Option<Term> {
    let texts = operands(node, children)?;
    let value = rounded(node, texts)? + 0.0;
    if value != 0.0 && !(LEAST_WRITTEN..MOST_WRITTEN).contains(&value.abs()) {
        return None;
    }
    let text = value.to_string();
    let literal = Term::new("literal", Some(&text), Vec::new());
    let single = |text: &str| text.parse().is_ok_and(is_single);
    let loses_single = single(texts.0) && single(texts.1) && !is_single(value);
    let is_same = Rational::of_decimal(&text) == Some(exact(node, texts)?);
    (is_exact_number(&literal) && is_same && !loses_single).then_some(literal)
}
