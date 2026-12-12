//! `normalized` and `headWord` of the shared name matching, and the words a message is split into.

const WORD_SEPARATORS: [char; 2] = ['_', '-'];

pub fn is_js_space(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{feff}') || (character.is_whitespace() && character != '\u{85}')
}

/// Letters and digits only, lower case; the two characters that fold to ASCII letters under `/iu` stay.
pub fn normalized(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '\u{17f}' || *c == '\u{212a}').collect::<String>().to_lowercase()
}

fn breaks_before(units: &[char], at: usize) -> bool {
    let Some(&current) = units.get(at) else { return false };
    let Some(&previous) = at.checked_sub(1).and_then(|before| units.get(before)) else { return false };
    let lower_or_digit = previous.is_ascii_lowercase() || previous.is_ascii_digit();
    (lower_or_digit && current.is_ascii_uppercase())
        || (previous.is_ascii_uppercase() && current.is_ascii_uppercase() && units.get(at + 1).is_some_and(char::is_ascii_lowercase))
}

fn is_separator(character: char) -> bool {
    WORD_SEPARATORS.contains(&character) || is_js_space(character)
}

pub fn head_word(name: &str) -> String {
    let units: Vec<char> = name.chars().collect();
    let (mut piece, mut at) = (0, 0);
    while at < units.len() {
        if breaks_before(&units, at) {
            if at != piece {
                piece = at;
            }
            at += 1;
        } else if is_separator(units[at]) {
            let mut end = at;
            while end < units.len() && is_separator(units[end]) {
                end += 1;
            }
            piece = end;
            at = end;
        } else {
            at += 1;
        }
    }
    let last: String = units[piece..].iter().collect();
    let lowered = last.to_lowercase();
    lowered.strip_suffix('s').map_or(lowered.clone(), String::from)
}

/// `message.split(/[^\w$]+/u)`.
pub fn words_of(message: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    let mut separating = false;
    for character in message.chars() {
        if character.is_ascii_alphanumeric() || character == '_' || character == '$' {
            separating = false;
            current.push(character);
        } else if !separating {
            separating = true;
            pieces.push(std::mem::take(&mut current));
        }
    }
    pieces.push(current);
    pieces
}
