//! Which names of a file speak of a secret, and what sits around such a name.
use crate::engine::source::{SourceFile, ancestor, parent, walk};
use crate::java::spotbugs::Context;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use tree_sitter::Node;

/// Words that name a value an attacker must not guess.
const SECRET_WORDS: &[&str] = &[
    "token",
    "tokens",
    "password",
    "passwords",
    "passwd",
    "pwd",
    "secret",
    "secrets",
    "salt",
    "nonce",
    "key",
    "keys",
    "session",
    "otp",
    "code",
    "codes",
    "csrf",
    "uuid",
    "id",
    "ids",
    "pin",
    "iv",
    "credential",
    "credentials",
    "auth",
    "captcha",
    "reset",
    "invite",
    "invitation",
    "sid",
    "jwt",
    "challenge",
    "activation",
    "verification",
    "signature",
    "apikey",
    "passcode",
];

/// Parts of a run-together lower-case name that still name a secret (`apikey`, `resetpassword`).
const SECRET_PARTS: &[&str] = &[
    "password", "passwd", "passcode", "secret", "token", "apikey", "nonce", "csrf",
];

const DECLARATIONS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "class_declaration",
    "record_declaration",
    "enum_declaration",
];

const STATEMENTS: &[&str] = &[
    "expression_statement",
    "local_variable_declaration",
    "return_statement",
    "field_declaration",
    "if_statement",
    "for_statement",
    "while_statement",
    "constant_declaration",
];

/// The words of a name, split at `_`, at digits, before an upper-case letter that follows a lower-case one and before
/// the last capital of an acronym (`OTPCode` is `otp` and `code`); digits are dropped.
pub(crate) fn words(name: &str) -> Vec<String> {
    let mut found = Vec::new();
    any_word(name, |word| {
        found.push(word.to_string());
        false
    });
    found
}

/// Whether one of the words of a name is wanted, asked in order up to the first that is.
fn any_word(name: &str, mut wanted: impl FnMut(&str) -> bool) -> bool {
    let mut word = String::with_capacity(name.len());
    let mut letters = name.chars().peekable();
    let mut previous = None;
    while let Some(letter) = letters.next() {
        let ended = splits(previous, letter, letters.peek());
        if ended && !word.is_empty() && wanted(&word) {
            return true;
        }
        if ended {
            word.clear();
        }
        if letter.is_ascii_alphabetic() {
            word.push(letter.to_ascii_lowercase());
        }
        previous = Some(letter);
    }
    !word.is_empty() && wanted(&word)
}

/// Whether the word before a letter ends there.
fn splits(previous: Option<char>, letter: char, next: Option<&char>) -> bool {
    let after_lower = previous.is_some_and(|before| before.is_ascii_lowercase());
    let acronym_end =
        previous.is_some_and(|before| before.is_ascii_uppercase()) && next.is_some_and(char::is_ascii_lowercase);
    !letter.is_ascii_alphabetic() || (letter.is_ascii_uppercase() && (after_lower || acronym_end))
}

fn names_a_secret(name: &str) -> bool {
    any_word(name, |word| {
        SECRET_WORDS.contains(&word) || SECRET_PARTS.iter().any(|part| word.contains(part))
    })
}

/// Answers for one file whether a place sits around a secret, each name, statement and declaration looked at once.
pub(super) struct Around<'a> {
    pub(super) file: &'a SourceFile,
    names: RefCell<FxHashMap<&'a str, bool>>,
    statements: RefCell<FxHashMap<usize, bool>>,
    declarations: RefCell<FxHashMap<usize, bool>>,
}

impl<'a> Around<'a> {
    pub(super) fn of(context: &Context<'a>) -> Around<'a> {
        Around {
            file: context.file,
            names: RefCell::default(),
            statements: RefCell::default(),
            declarations: RefCell::default(),
        }
    }

    /// Whether the statement around the node, the method or constructor that holds it, or a class around it names a
    /// secret.
    pub(super) fn a_secret(&self, node: Node) -> bool {
        ancestor(node, STATEMENTS).is_some_and(|statement| self.in_statement(statement)) || self.in_declaration(node)
    }

    fn in_statement(&self, statement: Node) -> bool {
        remembered(&self.statements, statement.id(), || {
            let mut named = false;
            walk(statement, |part| {
                named = named || (part.kind() == "identifier" && self.named(part));
            });
            named
        })
    }

    fn in_declaration(&self, node: Node) -> bool {
        let mut at = parent(node);
        while let Some(place) = at {
            if DECLARATIONS.contains(&place.kind()) {
                return remembered(&self.declarations, place.id(), || {
                    place.child_by_field_name("name").is_some_and(|name| self.named(name)) || self.in_declaration(place)
                });
            }
            at = parent(place);
        }
        false
    }

    fn named(&self, name: Node) -> bool {
        let name = self.file.text_of(name);
        remembered(&self.names, name, || names_a_secret(name))
    }
}

/// The answer kept under `key`, worked out the first time. `answer` may ask for other keys on its way.
fn remembered<K: std::hash::Hash + Eq>(
    kept: &RefCell<FxHashMap<K, bool>>,
    key: K,
    answer: impl FnOnce() -> bool,
) -> bool {
    if let Some(known) = kept.borrow().get(&key) {
        return *known;
    }
    let found = answer();
    kept.borrow_mut().insert(key, found);
    found
}

#[cfg(test)]
mod tests {
    use super::{names_a_secret, words};

    #[test]
    fn splits_names_into_lower_case_words() {
        for (name, expected) in [
            ("resetPassword", vec!["reset", "password"]),
            ("OTPCode", vec!["otp", "code"]),
            ("API_KEY2x", vec!["api", "key", "x"]),
            ("__", vec![]),
            ("éclair", vec!["clair"]),
            ("ID", vec!["id"]),
        ] {
            assert_eq!(words(name), expected, "{name}");
        }
    }

    #[test]
    fn finds_a_secret_in_any_word() {
        for name in ["userToken", "myapikeys", "pin", "RESET_AT", "a1Salt"] {
            assert!(names_a_secret(name), "{name}");
        }
        for name in ["monkey", "keyboard", "spinner", "", "index9"] {
            assert!(!names_a_secret(name), "{name}");
        }
    }
}
