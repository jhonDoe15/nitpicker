//! The solver term of a node, as the logic comparison reads it.
use crate::near::tree::{Node, Tree, json_text};
use crate::typescript::rules::logic_terms::{Term, print::print};
use crate::typescript::support::numbers::js_number;
use std::collections::HashMap;

pub struct Scope {
    pub parameters: HashMap<String, Term>,
    pub locals: HashMap<String, Option<Term>>,
    pub strict_equality: bool,
}

const INTEGER_TYPES: [&str; 20] = [
    "int", "long", "short", "byte", "Int", "Long", "Short", "Byte", "int8", "int16", "int32", "rune", "int64", "uint",
    "uint8", "uint16", "uint32", "uint64", "uintptr", "byte",
];

pub fn is_integer_type(node: &Node) -> bool {
    node.is("type")
        && node
            .value
            .as_deref()
            .is_some_and(|value| INTEGER_TYPES.contains(&value))
}

fn of(kind: &'static str, value: Option<&str>, children: Vec<Term>) -> Term {
    Term::new(kind, value, children)
}

fn is_integer_text(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_integral(term: &Term) -> bool {
    term.integer || (term.kind == "literal" && term.value().is_some_and(is_integer_text))
}

fn integer_value(text: &str) -> Option<f64> {
    let body = text.strip_suffix('l').unwrap_or(text);
    let (radix, digits) = if let Some(rest) = body.strip_prefix("0x") {
        (16, rest)
    } else if let Some(rest) = body.strip_prefix("0b") {
        (2, rest)
    } else if body.len() > 1 && body.starts_with("0o") {
        (8, &body[2..])
    } else if body.len() > 1 && body.starts_with('0') && body.bytes().all(|byte| (b'0'..=b'7').contains(&byte)) {
        (8, &body[1..])
    } else {
        (10, body)
    };
    let is_digits = !digits.is_empty()
        && digits
            .chars()
            .all(|digit| digit.is_digit(radix) && !digit.is_ascii_uppercase());
    if !is_digits {
        return None;
    }
    let value = u128::from_str_radix(digits, radix).unwrap_or(u128::MAX);
    Some(if value <= (1 << 53) - 1 { value as f64 } else { f64::NAN })
}

fn number_value(text: &str) -> f64 {
    let value = integer_value(text).unwrap_or_else(|| {
        let body = text.strip_suffix(['f', 'd']).unwrap_or(text);
        js_parse(body)
    });
    if text.ends_with('f') && f64::from(value as f32) != value {
        return f64::NAN;
    }
    value
}

/// `Number(text)` of JavaScript for the number literals that remain: decimal and radix forms.
fn js_parse(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0b", 2), ("0B", 2), ("0o", 8), ("0O", 8)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return u128::from_str_radix(digits, radix).map_or(f64::NAN, |value| value as f64);
        }
    }
    let is_decimal = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || b".eE+-".contains(&byte));
    if is_decimal {
        text.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

fn literal_term(node: &Node) -> Option<Term> {
    let value = node.value.as_deref();
    match node.literal.as_deref() {
        Some("number") => {
            let number = number_value(value?);
            number
                .is_finite()
                .then(|| of("literal", Some(&js_number(number)), Vec::new()))
        }
        Some("boolean" | "null") => Some(of("literal", value, Vec::new())),
        literal => {
            let tagged = format!("{}:{}", literal.unwrap_or(""), value.unwrap_or("undefined"));
            let mut quoted = String::new();
            json_text(&mut quoted, Some(&tagged));
            Some(of("literal", Some(&quoted), Vec::new()))
        }
    }
}

fn value_atom(built: Term) -> Term {
    let integral = built.children.iter().all(is_integral);
    let mut atom = of("name", Some(&format!("#value {}", print(&built))), Vec::new());
    atom.integer = integral;
    atom
}

fn extreme_of(node: &Node, operands: &[Term]) -> Option<Term> {
    let callee = node.children.first()?;
    let written = |node: &Node| node.text.clone().or_else(|| node.value.clone());
    let name = if callee.is("name") && callee.binding.as_deref() == Some("free") {
        written(callee)
    } else {
        let owner = callee.children.first();
        let is_math = owner
            .is_some_and(|owner| owner.is("name") && matches!(written(owner).as_deref(), Some("Math" | "StrictMath")));
        callee.value.clone().filter(|_| callee.is("member") && is_math)
    };
    let relation = match name.as_deref()? {
        "min" | "minOf" => "<=",
        "max" | "maxOf" => ">=",
        _ => return None,
    };
    let [_, left, right] = operands else { return None };
    let test = of("binary", Some(relation), vec![left.clone(), right.clone()]);
    Some(of("conditional", None, vec![test, left.clone(), right.clone()]))
}

fn char_code(operand: Term, source: &Node) -> Term {
    let inner = (source.literal.as_deref() == Some("char"))
        .then(|| source.value.as_deref()?.strip_prefix('\'')?.strip_suffix('\''))
        .flatten();
    let mut characters = inner.unwrap_or("").chars();
    match (characters.next(), characters.next()) {
        (Some(only), None) if only != '\\' && only != '\'' => {
            of("literal", Some(&u32::from(only).to_string()), Vec::new())
        }
        _ => operand,
    }
}

fn printed_operand(operand: &Term, source: &Node) -> String {
    if source.is("literal") {
        let literal = source.literal.as_deref().unwrap_or("undefined");
        return format!("{literal}:{}", source.value.as_deref().unwrap_or("undefined"));
    }
    print(operand)
}

fn opaque_term(node: &Node, operands: &[Term]) -> Term {
    let written = node.value.as_deref().unwrap_or("");
    let positive = match written {
        "!=" => Some("=="),
        "!==" => Some("==="),
        "is not" => Some("is"),
        _ => None,
    };
    let relation = positive.unwrap_or(written);
    let mut printed: Vec<String> = operands
        .iter()
        .zip(&node.children)
        .map(|(operand, source)| printed_operand(operand, source))
        .collect();
    if matches!(relation, "==" | "===" | "is") {
        printed.sort_by(|left, right| crate::near::tree::compare_text(left, right));
    }
    let atom = of(
        "name",
        Some(&format!("#opaque {relation} {}", printed.join(" "))),
        Vec::new(),
    );
    match positive {
        Some(_) => of("unary", Some("!"), vec![atom]),
        None => atom,
    }
}

fn is_identity_test(node: &Node) -> bool {
    matches!(node.value.as_deref(), Some("is" | "is not"))
        && !node
            .children
            .iter()
            .any(|child| child.literal.as_deref() == Some("null"))
}

fn binary_term(node: &Node, operands: Vec<Term>, scope: &Scope) -> Option<Term> {
    let value = node.value.as_deref();
    if matches!(value, Some("&&" | "||")) {
        return Some(of("logical", value, operands));
    }
    let compares = matches!(value, Some("==" | "!=" | "<" | "<=" | ">" | ">="));
    let sides: Vec<Term> = operands
        .into_iter()
        .take(2)
        .zip(&node.children)
        .map(|(operand, source)| if compares { char_code(operand, source) } else { operand })
        .collect();
    if sides.len() < 2 {
        return None;
    }
    if is_identity_test(node) {
        return Some(opaque_term(node, &sides));
    }
    let is_arithmetic = matches!(value, Some("+" | "-" | "*" | "/" | "%"));
    if is_arithmetic && sides.iter().any(|side| side.kind != "literal") {
        return Some(value_atom(of("binary", value, sides)));
    }
    let strict = match value {
        Some("==" | "is") if scope.strict_equality => Some("==="),
        Some("!=" | "is not") if scope.strict_equality => Some("!=="),
        other => other,
    };
    Some(of("binary", strict, sides))
}

fn converted(node: &Node, children: Vec<Term>, scope: &Scope) -> Option<Term> {
    let value = node.value.as_deref();
    match &*node.kind {
        "literal" => literal_term(node),
        "name" if node.binding.as_deref() == Some("free") => {
            let free = format!("free:{}", value.unwrap_or("undefined"));
            Some(of("name", Some(&free), Vec::new()))
        }
        "name" => {
            let name = value?;
            let local = scope.locals.get(name).and_then(Option::as_ref);
            local.or_else(|| scope.parameters.get(name)).cloned()
        }
        "this" => Some(of("this", None, Vec::new())),
        "member" => Some(of("member", value, children)),
        "index" => Some(of("index", None, children)),
        "call" => extreme_of(node, &children).or_else(|| Some(of("call", None, children))),
        "unary" => match value {
            Some("-") if children.iter().any(|child| child.kind != "literal") => {
                Some(value_atom(of("unary", value, children)))
            }
            Some("!" | "-") => Some(of("unary", value, children)),
            _ => None,
        },
        "binary" => binary_term(node, children, scope),
        "conditional" => Some(of("conditional", None, children)),
        _ => None,
    }
}

pub fn logic_term(node: &Tree, scope: &Scope) -> Option<Term> {
    let children: Option<Vec<Term>> = node.children.iter().map(|child| logic_term(child, scope)).collect();
    converted(node, children?, scope)
}
