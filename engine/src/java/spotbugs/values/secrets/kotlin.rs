//! FindSecBugs' two detectors of what the Kotlin compiler writes, which Java code can call too, measured on stubs:
//! `Intrinsics.areEqual(Object, Object)` between a non-empty constant and a value named like a password, and
//! `TuplesKt.to(Object, Object)` of a constant key that holds such a word and a constant value. Both look for more words
//! than the Java detectors beside them, in any case, anywhere in the name.
use super::equals::named;
use super::named::{chars_or_constant, constant};
use crate::java::helpers::arguments;
use crate::java::spotbugs::Context;
use tree_sitter::Node;

const WORDS: &[&str] = &[
    "password",
    "passwort",
    "passord",
    "parola",
    "pwd",
    "secretkey",
    "motdepasse",
    "heslo",
    "adgangskode",
    "clave",
    "senha",
    "wachtwoord",
    "losenord",
    "salasana",
    "geslo",
];

fn password(name: &str) -> bool {
    let lower = name.to_lowercase();
    WORDS.iter().any(|word| lower.contains(word))
}

/// Whether an `areEqual` call compares a password-named value with a constant.
pub fn compares(context: &Context, node: Node) -> bool {
    let [left, right] = arguments(node)[..] else {
        return false;
    };
    let filled = |side: Node| constant(context, side, 0).is_some_and(|text| !text.is_empty());
    (filled(right) && named(context, left, 0, password)) || (filled(left) && named(context, right, 0, password))
}

/// Whether a `to` call pairs a key that names a password with a hard-coded value.
pub fn pairs(context: &Context, node: Node) -> bool {
    let [key, value] = arguments(node)[..] else {
        return false;
    };
    constant(context, key, 0).is_some_and(|key| password(&key)) && chars_or_constant(context, value)
}
