//! The expression terms of `shared/logic`: an ESTree expression read as operators over leaves, the key two equal
//! terms share, and the rewrites that bring a condition to one normal form.
use std::fmt::Write as _;

pub mod estree;
pub mod normalize;
pub mod print;
pub mod purity;
pub mod rewrites;

use std::cmp::Ordering;

/// A term of `shared/logic`. Two terms are equal when they read the same; where in the source they came from
/// (`range`, as byte offsets) does not count.
#[derive(Clone, Debug)]
pub struct Term {
    pub kind: &'static str,
    pub value: Option<String>,
    pub children: Vec<Term>,
    pub range: Option<(u32, u32)>,
    pub loose: bool,
    pub assignment: bool,
    pub boolean: bool,
    pub integer: bool,
    pub model: Option<ValueModel>,
    pub bits: Option<u32>,
    pub signed: bool,
}

impl PartialEq for Term {
    fn eq(&self, other: &Term) -> bool {
        self.kind == other.kind
            && self.value == other.value
            && self.children == other.children
            && (
                self.loose,
                self.assignment,
                self.boolean,
                self.integer,
                self.model,
                self.bits,
                self.signed,
            ) == (
                other.loose,
                other.assignment,
                other.boolean,
                other.integer,
                other.model,
                other.bits,
                other.signed,
            )
    }
}

/// What is known about the value a call or property read gives, whatever its operands are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValueModel {
    Size,
    Index,
    Absolute,
    Random,
    Stable,
}

impl ValueModel {
    pub fn is_stable(self) -> bool {
        self != ValueModel::Random
    }
}

const EQUALITIES: [&str; 4] = ["==", "!=", "===", "!=="];
const COMPARISONS: [&str; 4] = ["<", "<=", ">", ">="];

impl Term {
    pub fn new(kind: &'static str, value: Option<&str>, children: Vec<Term>) -> Term {
        Term {
            kind,
            value: value.map(str::to_string),
            children,
            range: None,
            loose: false,
            assignment: false,
            boolean: false,
            integer: false,
            model: None,
            bits: None,
            signed: false,
        }
    }

    /// `withRange`: the same term, placed at `range`.
    pub fn placed(mut self, range: Option<(u32, u32)>) -> Term {
        self.range = range;
        self
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    pub fn is_logical(&self, operator: &str) -> bool {
        self.kind == "logical" && self.value() == Some(operator)
    }

    pub fn is_not(&self) -> bool {
        self.kind == "unary" && self.value() == Some("!")
    }

    pub fn is_boolean_literal(&self) -> bool {
        self.kind == "literal" && matches!(self.value(), Some("true" | "false"))
    }

    pub fn is_literal(&self, value: &str) -> bool {
        self.kind == "literal" && self.value() == Some(value)
    }

    pub fn is_equality(&self) -> bool {
        self.kind == "binary" && self.value().is_some_and(|operator| EQUALITIES.contains(&operator))
    }

    pub fn is_comparison(&self) -> bool {
        self.kind == "binary" && self.value().is_some_and(|operator| COMPARISONS.contains(&operator))
    }

    pub fn pair(&self) -> Option<(&Term, &Term)> {
        match self.children.as_slice() {
            [first, second, ..] => Some((first, second)),
            _ => None,
        }
    }
}

pub fn is_statement(term: &Term) -> bool {
    matches!(
        term.kind,
        "block" | "if" | "return" | "throw" | "break" | "continue" | "expression" | "declaration" | "statement"
    )
}

pub fn flipped_equality(operator: &str) -> Option<&'static str> {
    match operator {
        "==" => Some("!="),
        "!=" => Some("=="),
        "===" => Some("!=="),
        "!==" => Some("==="),
        _ => None,
    }
}

/// `not`: placed where its operand is, as the shared module does when no range is given.
pub fn not(operand: Term) -> Term {
    let range = operand.range;
    Term::new("unary", Some("!"), vec![operand]).placed(range)
}

/// `logical`: placed where its first operand is, as the shared module does when no range is given.
pub fn logical(operator: Option<&str>, operands: Vec<Term>) -> Term {
    let range = operands.first().and_then(|first| first.range);
    Term::new("logical", operator, operands).placed(range)
}

/// `JSON.stringify` of a string given as UTF-16 code units: lone surrogates become `\udxxx`.
pub fn json_units(units: &[u16]) -> String {
    let mut quoted = String::with_capacity(units.len() + 2);
    quoted.push('"');
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok('"') => quoted.push_str("\\\""),
            Ok('\\') => quoted.push_str("\\\\"),
            Ok('\u{8}') => quoted.push_str("\\b"),
            Ok('\u{c}') => quoted.push_str("\\f"),
            Ok('\n') => quoted.push_str("\\n"),
            Ok('\r') => quoted.push_str("\\r"),
            Ok('\t') => quoted.push_str("\\t"),
            Ok(control) if (control as u32) < 0x20 => {
                let _ = write!(quoted, "\\u{:04x}", control as u32);
            }
            Ok(other) => quoted.push(other),
            Err(lone) => {
                let _ = write!(quoted, "\\u{:04x}", lone.unpaired_surrogate());
            }
        }
    }
    quoted.push('"');
    quoted
}

pub fn json_text(text: &str) -> String {
    json_units(&text.encode_utf16().collect::<Vec<u16>>())
}

/// JavaScript's `<` on strings: by UTF-16 code unit.
pub fn js_order(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn push_key(term: &Term, text: &mut String) {
    if !term.children.is_empty() {
        text.push('(');
    }
    text.push_str(term.kind);
    if let Some(value) = term.value() {
        text.push(':');
        text.push_str(&json_text(value));
    }
    for child in &term.children {
        text.push(' ');
        push_key(child, text);
    }
    if !term.children.is_empty() {
        text.push(')');
    }
}

pub fn key(term: &Term) -> String {
    let mut text = String::new();
    push_key(term, &mut text);
    text
}

pub fn is_boolean_valued(term: &Term) -> bool {
    if term.boolean || term.is_boolean_literal() || term.is_not() || term.is_comparison() || term.is_equality() {
        return true;
    }
    if term.is_logical("&&") || term.is_logical("||") {
        return term.children.iter().all(is_boolean_valued);
    }
    term.kind == "conditional"
        && term.children.get(1).is_some_and(is_boolean_valued)
        && term.children.get(2).is_some_and(is_boolean_valued)
}

/// Whether any node of the term passes the test.
pub fn any_node(term: &Term, test: &dyn Fn(&Term) -> bool) -> bool {
    test(term) || term.children.iter().any(|child| any_node(child, test))
}
