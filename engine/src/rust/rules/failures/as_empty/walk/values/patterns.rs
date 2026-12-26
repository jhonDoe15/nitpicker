use super::{Fits, OTHER, Value, What};
use crate::rust::rules::support::{View, bound};

fn head(text: &str) -> &str {
    let end = text.find(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != ':');
    let path = &text[..end.unwrap_or(text.len())];
    path.rsplit("::").next().unwrap_or(path)
}

fn inner(view: &View, pattern: u32) -> Option<u32> {
    let own = view.field(pattern, "type");
    view.children(pattern).iter().copied().find(|child| Some(*child) != own)
}

fn is_open(view: &View, pattern: u32) -> bool {
    let name = view.text(pattern);
    view.kind(pattern) == "identifier" && name.starts_with(|first: char| first.is_ascii_lowercase() || first == '_')
}

fn holds_any(view: &View, pattern: u32) -> bool {
    match view.kind(pattern) {
        "mut_pattern" | "ref_pattern" | "reference_pattern" | "remaining_field_pattern" => view
            .children(pattern)
            .last()
            .is_none_or(|inner| holds_any(view, *inner)),
        _ => is_open(view, pattern) || view.text(pattern) == "_" || view.text(pattern) == "..",
    }
}

pub fn names_one_failure(view: &View, pattern: u32) -> bool {
    head(view.text(pattern)) == "Err" && fits(view, pattern, Value::due(What::Failed)) == Fits::No
}

pub fn is_of_an_option(view: &View, pattern: u32) -> bool {
    ["Some", "None"].contains(&head(view.text(pattern)))
}

pub fn excludes(view: &View, pattern: u32, parts: &[Value]) -> bool {
    match view.kind(pattern) {
        "match_pattern" => view
            .children(pattern)
            .first()
            .is_some_and(|own| excludes(view, *own, parts)),
        "or_pattern" => {
            let each = view.children(pattern);
            !each.is_empty() && each.iter().all(|one| excludes(view, *one, parts))
        }
        "tuple_pattern" if view.children(pattern).len() == parts.len() => {
            let mut each = view.children(pattern).iter().zip(parts);
            each.any(|(own, value)| value.due && fits(view, *own, *value) == Fits::No)
        }
        _ => false,
    }
}

fn of_failure(view: &View, pattern: u32) -> Fits {
    match head(view.text(pattern)) {
        "Err" => {
            let is_any = inner(view, pattern).is_none_or(|inner| holds_any(view, inner));
            if is_any { Fits::Yes } else { Fits::No }
        }
        "Ok" | "Some" | "None" => Fits::No,
        _ => Fits::Maybe,
    }
}

fn of_empty(view: &View, pattern: u32) -> Fits {
    let text = view.text(pattern);
    match head(text) {
        "Ok" => inner(view, pattern).map_or(Fits::Yes, |inner| fits(view, inner, Value::due(What::Empty))),
        "None" | "false" | "0" => Fits::Yes,
        "Some" | "Err" | "true" => Fits::No,
        _ if text == "[]" || text == "()" => Fits::Yes,
        _ if view.kind(pattern).ends_with("literal") => Fits::No,
        _ => Fits::Maybe,
    }
}

fn of_full(text: &str) -> Fits {
    match head(text) {
        "true" => Fits::Yes,
        "false" | "None" | "0" => Fits::No,
        _ => Fits::Maybe,
    }
}

pub fn fits(view: &View, pattern: u32, value: Value) -> Fits {
    match view.kind(pattern) {
        "match_pattern" => {
            let guard = view.field(pattern, "condition");
            let own = view
                .children(pattern)
                .iter()
                .copied()
                .find(|child| Some(*child) != guard);
            let found = own.map_or(Fits::Yes, |own| fits(view, own, value));
            return if guard.is_some() && found == Fits::Yes {
                Fits::Maybe
            } else {
                found
            };
        }
        "or_pattern" => {
            let each: Vec<Fits> = view
                .children(pattern)
                .iter()
                .map(|one| fits(view, *one, value))
                .collect();
            let any = |wanted: Fits| each.contains(&wanted);
            return if any(Fits::Yes) {
                Fits::Yes
            } else if any(Fits::Maybe) {
                Fits::Maybe
            } else {
                Fits::No
            };
        }
        "captured_pattern" => {
            return view
                .children(pattern)
                .last()
                .map_or(Fits::Maybe, |inner| fits(view, *inner, value));
        }
        _ if holds_any(view, pattern) => return Fits::Yes,
        _ => {}
    }
    if !value.due {
        return Fits::Maybe;
    }
    match value.what {
        What::Failed => of_failure(view, pattern),
        What::Empty => of_empty(view, pattern),
        What::Full => of_full(view.text(pattern)),
        _ => Fits::Maybe,
    }
}

pub fn given(view: &View, pattern: u32, value: Value) -> Vec<(String, Value)> {
    let text = view.text(pattern);
    let part = match value.what {
        What::Failed if text.contains("Err") => Value {
            what: What::Reason,
            ..value
        },
        What::Failed if holds_any(view, pattern) || view.kind(pattern) == "match_pattern" => value,
        What::Reason if holds_any(view, pattern) => value,
        What::Empty | What::Built if !text.contains("Some(") => value,
        What::Full if holds_any(view, pattern) => value,
        _ => OTHER,
    };
    bound(view, pattern).into_iter().map(|name| (name, part)).collect()
}
