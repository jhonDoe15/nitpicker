pub fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

pub fn decapitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

pub fn explicit(arguments: &str) -> Option<Option<String>> {
    let inside = arguments
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();
    let value = match inside.split_once("value") {
        Some((_, after)) if after.trim_start().starts_with('=') => {
            after.trim_start().trim_start_matches('=').trim_start()
        }
        _ if inside.is_empty() || inside.split(',').next()?.contains('=') => return None,
        _ => inside,
    };
    Some(value.strip_prefix('"').and_then(|rest| {
        let name = rest.split_once('"')?.0;
        Some(name.to_string())
    }))
}

pub fn class_named(arguments: &str) -> Option<String> {
    let before = arguments.split_once(".class")?.0;
    let name = before
        .rsplit(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .next()?;
    Some(name.to_string())
}

pub fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}
