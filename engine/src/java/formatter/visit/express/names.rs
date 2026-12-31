use crate::java::formatter::syntax::{Node, NodeKind};

const LOG_METHODS: [&str; 16] = [
    "at",
    "atConfig",
    "atDebug",
    "atFine",
    "atFiner",
    "atFinest",
    "atInfo",
    "atMostEvery",
    "atSevere",
    "atWarning",
    "every",
    "log",
    "logVarargs",
    "perUnique",
    "withCause",
    "withStackTrace",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    Upper,
    Lower,
    UpperCamel,
    LowerCamel,
}

/// A name of one capital letter is a class for google-java-format and a constant for palantir-java-format.
fn case_of(name: &str, is_palantir: bool) -> Case {
    let letters = || name.chars().filter(|character| character.is_alphabetic());
    let has_upper = letters().any(char::is_uppercase);
    let has_lower = letters().any(char::is_lowercase);
    match letters().next().is_some_and(char::is_uppercase) {
        true if has_lower || !is_palantir && name.encode_utf16().count() == 1 => Case::UpperCamel,
        true => Case::Upper,
        false if has_upper => Case::LowerCamel,
        false => Case::Lower,
    }
}

#[derive(Clone, Copy)]
enum State {
    Start,
    Type,
    StaticMember,
    Ambiguous,
}

/// The place of the last part of a dotted name that still reads as a type or one of its static members.
pub fn type_prefix(names: &[&str], is_palantir: bool) -> Option<usize> {
    let mut state = State::Start;
    let mut found = None;
    for (at, name) in names.iter().enumerate() {
        state = match (state, case_of(name, is_palantir)) {
            (State::StaticMember, _) | (State::Start | State::Ambiguous, Case::LowerCamel) => break,
            (State::Ambiguous, Case::Lower) => break,
            (_, Case::UpperCamel) => State::Type,
            (State::Type, _) => State::StaticMember,
            (State::Start | State::Ambiguous, Case::Upper) => State::Ambiguous,
            (State::Start, Case::Lower) => State::Start,
        };
        if matches!(state, State::Type | State::StaticMember) {
            found = Some(at);
        }
    }
    found
}

pub fn is_log_method(name: &str) -> bool {
    LOG_METHODS.contains(&name)
}

/// What the brackets of an array element stand behind.
pub fn array_base<'n, 't>(mut node: &'n Node<'t>) -> &'n Node<'t> {
    while let NodeKind::Index(array, _) = &node.kind {
        node = array;
    }
    node
}

/// The names in a chain up to its first call or array element.
pub fn simple_names<'t>(items: &[&Node<'t>]) -> Vec<&'t str> {
    let mut names = Vec::new();
    for item in items {
        let base = array_base(item);
        let is_last = !matches!(item.kind, NodeKind::Select(..) | NodeKind::Identifier(_));
        match &base.kind {
            NodeKind::Select(_, name) | NodeKind::Identifier(name) | NodeKind::Call { name, .. } => names.push(*name),
            _ => break,
        }
        if is_last {
            break;
        }
    }
    names
}
