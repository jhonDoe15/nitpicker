//! The words of a name, as `shared/naming/name-words.mts` and `name-matching.mts` split it.

/// The parts between capitals, `_`, `-` and spaces. A separator at an end leaves an empty part there.
fn parts(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let is_separator = |letter: char| matches!(letter, '_' | '-') || letter.is_whitespace();
    let mut parts = vec![String::new()];
    for (at, letter) in letters.iter().copied().enumerate() {
        let before = at.checked_sub(1).map(|at| letters[at]);
        let after_separator = before.is_some_and(is_separator);
        if is_separator(letter) {
            if !after_separator {
                parts.push(String::new());
            }
            continue;
        }
        let starts = letter.is_ascii_uppercase()
            && before.is_some_and(|before| {
                before.is_ascii_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_ascii_uppercase() && letters.get(at + 1).is_some_and(char::is_ascii_lowercase))
            });
        if starts {
            parts.push(String::new());
        }
        parts.last_mut().expect("a part").extend(letter.to_lowercase());
    }
    parts
}

pub fn words(name: &str) -> Vec<String> {
    let mut words = parts(name);
    words.retain(|word| !word.is_empty());
    words
}

/// The last word without the `s` of a plural.
pub fn head_word(name: &str) -> String {
    let last = parts(name).pop().unwrap_or_default();
    last.strip_suffix('s').map(str::to_string).unwrap_or(last)
}

pub fn initials(name: &str) -> String {
    parts(name).iter().filter_map(|part| part.chars().next()).collect()
}

/// The letters and digits alone.
pub fn normalized(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}
