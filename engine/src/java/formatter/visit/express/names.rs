#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    Upper,
    Lower,
    UpperCamel,
    LowerCamel,
}

fn case_of(name: &str) -> Case {
    let letters = || name.chars().filter(|character| character.is_alphabetic());
    let has_upper = letters().any(char::is_uppercase);
    let has_lower = letters().any(char::is_lowercase);
    match letters().next().is_some_and(char::is_uppercase) {
        true if has_lower || name.encode_utf16().count() == 1 => Case::UpperCamel,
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
pub fn type_prefix(names: &[&str]) -> Option<usize> {
    let mut state = State::Start;
    let mut found = None;
    for (at, name) in names.iter().enumerate() {
        state = match (state, case_of(name)) {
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
