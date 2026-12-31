//! The names in sight of a check, and which names are made from others.
use crate::java::review::source::{At, Source, Span};

fn is_declared(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    let typed = matches!(before, ">" | "]")
        || (source.is_name(index - 1)
            && !matches!(
                before,
                "return" | "else" | "new" | "throw" | "case" | "in" | "is" | "as" | "if" | "while"
            ));
    typed && source.is_name(index) && matches!(source.text(index + 1), "=" | ";" | "," | ")" | ":")
}

/// Whether the code before `at` in its method declares a name. Outside of methods, any declaration outside of them
/// counts.
pub fn is_in_sight(source: &Source, name: &str, at: At) -> bool {
    let declares = |index: At| source.text(index) == name && is_declared(source, index);
    match source.frame_at(at).map(|frame| &source.frames[frame]) {
        Some(frame) => frame.has_param(name) || (frame.body.from..at).any(declares),
        None => (0..source.len()).any(|index| declares(index) && source.frame_at(index).is_none()),
    }
}

/// Whether some assignment or pattern of the file makes `checked` from `named`.
pub fn is_derived(source: &Source, checked: &str, named: &str) -> bool {
    (0..source.len())
        .filter(|index| source.text(*index) == checked)
        .any(|index| {
            let bound = source.text(index - 2) == "instanceof" && source.text(index - 3) == named;
            let assigned = || {
                let end = source.find(index + 2, |text| text == ";").unwrap_or(source.len());
                source.has_text(Span::new(index + 2, end), |text| text == named)
            };
            bound || (source.text(index + 1) == "=" && assigned())
        })
}
