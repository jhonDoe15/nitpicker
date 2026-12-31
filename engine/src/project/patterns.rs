//! JavaScript regular expressions as Rust's: the shared files hold them in JavaScript's spelling, where `\w`, `\d`,
//! `\b` and `\s` take other characters than in Rust.
use regex::Regex;

/// The members of a class that takes what `\s` takes in JavaScript.
pub const SPACE: &str =
    r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

fn class(escaped: char) -> Option<String> {
    Some(match escaped {
        'w' => "[0-9A-Za-z_]".to_string(),
        'd' => "[0-9]".to_string(),
        's' => format!("[{SPACE}]"),
        'S' => format!("[^{SPACE}]"),
        'b' => r"(?-u:\b)".to_string(),
        _ => return None,
    })
}

/// The regular expression `source` with the flag `u`, and `i` for any case. For one without references, look-around
/// or a bare `.`, of nitpicker's own.
pub fn js_regex(source: &str, any_case: bool) -> Regex {
    let mut spelled = String::from(if any_case { "(?i)" } else { "" });
    let mut characters = source.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            spelled.push(character);
            continue;
        }
        let escaped = characters.next().unwrap_or('\\');
        match class(escaped) {
            Some(class) => spelled.push_str(&class),
            None => spelled.extend(['\\', escaped]),
        }
    }
    Regex::new(&spelled).expect("a pattern of nitpicker")
}
