//! The names that the templates of a Kotlin string use.
use super::{Kind, Token};
use regex::Regex;
use std::sync::OnceLock;

/// `${code}` with the code as the first group, or `$name` with the name as the second.
pub fn template() -> &'static Regex {
    static TEMPLATE: OnceLock<Regex> = OnceLock::new();
    TEMPLATE.get_or_init(|| Regex::new(r"\$\{([^}]*)\}|\$([\p{L}_][\p{L}\p{N}_]*)").expect("pattern"))
}

fn patterns() -> &'static [Regex; 2] {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r#""(?:\\[^\n\r\u{2028}\u{2029}]|[^"\\])*""#,
            r"[\p{L}_$][\p{L}\p{N}_$]*",
        ]
        .map(|pattern| Regex::new(pattern).expect("pattern"))
    })
}

impl<'a> Token<'a> {
    /// The names in the templates of a string token, those inside a string of a template left out.
    pub fn template_names(&self, kotlin: bool) -> Vec<&'a str> {
        let mut names = Vec::new();
        if !kotlin || self.kind != Kind::String || !self.text.contains('$') {
            return names;
        }
        let [quoted, name] = patterns();
        for found in template().captures_iter(self.text) {
            if let Some(plain) = found.get(2) {
                names.push(plain.as_str());
            } else if let Some(code) = found.get(1) {
                for part in quoted.split(code.as_str()) {
                    names.extend(name.find_iter(part).map(|name| name.as_str()));
                }
            }
        }
        names
    }
}
