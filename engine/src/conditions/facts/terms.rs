//! The solver term of a condition.
use super::opaque::{References, is_opaque};
use crate::conditions::node::{Names, Node, Tree, written};
use crate::near::findings::literals::{number_value, plain_char};
use crate::near::text::{compare_text, json_text};
use crate::typescript::rules::logic_terms::print::print;
use crate::typescript::rules::logic_terms::{Term, ValueModel};
use crate::typescript::support::numbers::js_number;

/// How the names and operators of a unit read as terms.
#[derive(Clone, Copy, Default)]
pub struct TermScope<'s> {
    /// The names that hold whole numbers.
    pub integers: Option<&'s Names>,
    /// Whether a comparison with `true` or `false` says nothing about the other side, as in Python.
    pub loose_booleans: bool,
    /// Whether whole numbers never wrap around, as in Python.
    pub unbounded: bool,
    pub references: Option<References<'s>>,
}

impl TermScope<'_> {
    pub fn plain() -> TermScope<'static> {
        TermScope::default()
    }
}

fn is_integral(term: &Term) -> bool {
    let is_whole = |text: &str| {
        let digits = text.strip_prefix('-').unwrap_or(text);
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    };
    term.integer
        || matches!(term.model, Some(ValueModel::Size | ValueModel::Index))
        || (term.kind == "literal" && term.value().is_some_and(is_whole))
}

fn literal_term(node: &Node) -> Option<Term> {
    let value = node.value.as_deref();
    let term = |value: Option<&str>| Some(Term::new("literal", value, Vec::new()));
    if node.width.is_some() {
        return term(value);
    }
    match node.literal {
        Some("number") => {
            let number = number_value(value.expect("condition tree: a number has a value"));
            number.is_finite().then(|| term(Some(&js_number(number)))).flatten()
        }
        Some("boolean" | "null") => term(value),
        literal => {
            let mut quoted = String::new();
            let tagged = format!("{}:{}", literal.unwrap_or(""), value.unwrap_or("undefined"));
            json_text(&mut quoted, Some(&tagged));
            term(Some(&quoted))
        }
    }
}

/// An arithmetic value as an unknown of its own, unless its numbers never wrap around.
fn value_atom(built: Term, scope: &TermScope) -> Term {
    let integer = built.children.iter().all(is_integral);
    if integer && scope.unbounded && matches!(built.value(), Some("+" | "-" | "*")) {
        return built;
    }
    let mut atom = Term::new("name", Some(&format!("#value {}", print(&built))), Vec::new());
    atom.integer = integer;
    atom
}

/// The smaller or larger of two values, as a choice between them.
fn extreme_of(node: &Node, operands: &[Term]) -> Option<Term> {
    let callee = node.first();
    let name = if callee.is_name("free") {
        callee.text.as_ref().or(callee.value.as_ref())
    } else {
        let owner = callee.children.first().filter(|_| callee.is("member"));
        let is_math = owner.is_some_and(|owner| owner.is("name") && matches!(owner.source(), "Math" | "StrictMath"));
        callee.value.as_ref().filter(|_| is_math)
    };
    let relation = match name.map(|name| &**name)? {
        "min" | "minOf" => "<=",
        "max" | "maxOf" => ">=",
        _ => return None,
    };
    let [_, left, right] = operands else { return None };
    let test = Term::new("binary", Some(relation), vec![left.clone(), right.clone()]);
    Some(Term::new("conditional", None, vec![test, left.clone(), right.clone()]))
}

fn char_term(operand: Term, source: &Node) -> Term {
    let code = source
        .value
        .as_deref()
        .filter(|_| source.literal == Some("char"))
        .and_then(plain_char);
    code.map_or(operand, |code| {
        Term::new("literal", Some(&code.to_string()), Vec::new())
    })
}

/// A comparison that proves nothing about its sides, as an unknown of its own.
fn opaque_term(node: &Node, operands: &[Term]) -> Term {
    let written_operator = node.value.as_deref().unwrap_or_default();
    let positive = match written_operator {
        "!=" => Some("=="),
        "!==" => Some("==="),
        "is not" => Some("is"),
        _ => None,
    };
    let relation = positive.unwrap_or(written_operator);
    let mut sides: Vec<String> = operands
        .iter()
        .zip(&node.children)
        .map(|(operand, source)| match source.is("literal") {
            true => format!(
                "{}:{}",
                source.literal.unwrap_or("undefined"),
                written(source.value.as_ref())
            ),
            false => print(operand),
        })
        .collect();
    if matches!(relation, "==" | "===" | "is") {
        sides.sort_by(|left, right| compare_text(left, right));
    }
    let atom = Term::new(
        "name",
        Some(&format!("#opaque {relation} {}", sides.join(" "))),
        Vec::new(),
    );
    match positive {
        Some(_) => Term::new("unary", Some("!"), vec![atom]),
        None => atom,
    }
}

fn is_identity_test(node: &Node) -> bool {
    node.value_in(&["is", "is not"]) && !node.children.iter().any(|child| child.literal == Some("null"))
}

fn binary_term(node: &Node, operands: Vec<Term>, scope: &TermScope) -> Option<Term> {
    let value = node.value.as_deref();
    if matches!(value, Some("&&" | "||")) {
        return Some(Term::new("logical", value, operands));
    }
    let is_equality = matches!(value, Some("==" | "!="));
    if is_equality && scope.loose_booleans && node.children.iter().any(|child| child.literal == Some("boolean")) {
        return None;
    }
    let compares = is_equality || matches!(value, Some("<" | "<=" | ">" | ">="));
    let sides: Vec<Term> = operands
        .into_iter()
        .zip(&node.children)
        .take(2)
        .map(|(operand, source)| if compares { char_term(operand, source) } else { operand })
        .collect();
    if sides.len() < 2 {
        return None;
    }
    if node.width.is_some() {
        return Some(Term::new("binary", value, sides));
    }
    let is_reference_test = || scope.references.is_some_and(|references| is_opaque(node, references));
    if is_identity_test(node) || is_reference_test() {
        return Some(opaque_term(node, &sides));
    }
    let is_arithmetic = matches!(value, Some("+" | "-" | "*" | "/" | "%"));
    if is_arithmetic && sides.iter().any(|side| side.kind != "literal") {
        return Some(value_atom(Term::new("binary", value, sides), scope));
    }
    let strict = match value {
        Some("==" | "is") => Some("==="),
        Some("!=" | "is not") => Some("!=="),
        other => other,
    };
    Some(Term::new("binary", strict, sides))
}

fn unary_term(node: &Node, operands: Vec<Term>, scope: &TermScope) -> Option<Term> {
    let value = node.value.as_deref();
    let is_computed = operands.iter().any(|operand| operand.kind != "literal");
    let built = Term::new("unary", value, operands);
    match value {
        _ if node.width.is_some() => Some(built),
        Some("-") if is_computed => Some(value_atom(built, scope)),
        Some("!" | "-") => Some(built),
        _ => None,
    }
}

fn call_term(node: &Node, mut operands: Vec<Term>) -> Term {
    let value = node.value.as_deref();
    match node.operation {
        Some("abs") => Term::new("abs", None, vec![operands.swap_remove(1)]),
        Some("cast") => {
            let callee = operands.swap_remove(0);
            let converted = callee.children.into_iter().next();
            Term::new(
                "cast",
                value,
                vec![converted.expect("condition tree: a conversion has a receiver")],
            )
        }
        _ => extreme_of(node, &operands).unwrap_or_else(|| Term::new("call", None, operands)),
    }
}

fn name_term(node: &Node, scope: &TermScope) -> Option<Term> {
    if node.binding == Some("free") {
        let free = format!("free:{}", written(node.value.as_ref()));
        return Some(Term::new("name", Some(&free), Vec::new()));
    }
    let name = node.value.as_ref()?;
    let mut term = Term::new("name", Some(&format!("bound:{name}")), Vec::new());
    term.integer = scope.integers.is_some_and(|integers| integers.contains(name));
    Some(term)
}

fn converted(node: &Node, operands: Vec<Term>, scope: &TermScope) -> Option<Term> {
    let value = node.value.as_deref();
    match node.kind {
        "literal" => literal_term(node),
        "name" => name_term(node, scope),
        "this" => Some(Term::new("this", None, Vec::new())),
        "member" => Some(Term::new("member", value, operands)),
        "index" => Some(Term::new("index", None, operands)),
        "call" => Some(call_term(node, operands)),
        "expression" => (node.operation == Some("cast")).then(|| Term::new("cast", value, operands)),
        "unary" => unary_term(node, operands, scope),
        "binary" => binary_term(node, operands, scope),
        "conditional" => Some(Term::new("conditional", None, operands)),
        _ => None,
    }
}

/// The term, or nothing when a part of the node has no meaning to the solver.
pub fn term_of(node: &Tree, scope: &TermScope) -> Option<Term> {
    let is_known = matches!(
        node.kind,
        "literal" | "name" | "this" | "member" | "index" | "call" | "expression" | "unary" | "binary" | "conditional"
    );
    if !is_known {
        return None;
    }
    let operands: Option<Vec<Term>> = node.children.iter().map(|child| term_of(child, scope)).collect();
    let mut term = converted(node, operands?, scope)?;
    if node.model.is_some() {
        term.model = node.model;
    }
    if node.helper.is_some() {
        term.helper.clone_from(&node.helper);
    }
    if let Some(width) = node.width {
        term.bits = Some(width.bits);
        term.signed = width.signed;
    }
    Some(match node.unstable {
        true => Term::new("call", None, vec![term]),
        false => term,
    })
}
