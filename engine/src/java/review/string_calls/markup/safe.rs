//! Which values can go into markup as they are: numbers, plain strings, constants, class names and escaped text.
use super::names;
use crate::java::review::source::{Source, Span};
use crate::java::review::string_calls::names::{Names, numeric};
use crate::java::tokens::Kind;
use regex::Regex;
use std::sync::OnceLock;

pub struct Safe<'a> {
    names: Names<'a>,
}

struct Patterns {
    escaped: Regex,
    class_name: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    let regex = |pattern: &str| Regex::new(pattern).expect("pattern");
    PATTERNS.get_or_init(|| Patterns {
        escaped: regex("(?i)escape|encode|sanitize|html|quote|clean"),
        class_name: regex(concat!(
            r"^(?:(?:(?:[0-9A-Za-z_$]+\.)*[0-9A-Za-z_$]+\.class|(?:this\.)?getClass\(\))",
            r"\.get(?:Simple|Canonical)?Name\(\)",
            r"|(?:[0-9A-Za-z_$]+\.)*[0-9A-Za-z_$]+::class(?:\.java)?",
            r"\.(?:simpleName|qualifiedName|name|canonicalName))$",
        )),
    })
}

fn is_count(text: &str) -> bool {
    matches!(text, "length" | "size" | "count" | "toInt" | "toLong" | "ordinal")
}

/// Whether a value is a constant of another type, such as `Limits.MAX`.
fn is_foreign_constant(source: &Source, value: Span) -> bool {
    let tokens = source.slice(value);
    let dotted = tokens.iter().enumerate().all(|(at, token)| {
        if at % 2 == 0 {
            token.kind == Kind::Identifier
        } else {
            token.text == "."
        }
    });
    dotted
        && tokens.len() > 1
        && tokens.len() % 2 == 1
        && tokens.last().is_some_and(|token| names::is_constant(token.text))
}

fn last_segment(code: &str) -> &str {
    let code = code.trim();
    let code = code.strip_suffix("()").unwrap_or(code);
    code.rsplit('.').next().unwrap_or(code)
}

impl<'a> Safe<'a> {
    pub fn read(source: &Source<'a>) -> Safe<'a> {
        let mut names = numeric(source);
        names.extend(names::literals(source));
        names.extend(names::enum_values(source));
        names.extend(names::constants(source));
        Safe { names }
    }

    pub fn is_name(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// Whether the code of a `${code}` gives safe text.
    pub fn is_code(&self, code: &str) -> bool {
        let last = last_segment(code);
        self.is_name(code.trim())
            || (code.contains('.') && names::is_constant(last))
            || patterns().escaped.is_match(code)
            || is_count(last)
    }

    pub fn is_value(&self, source: &Source, value: Span) -> bool {
        if let Some(only) = source.only(value) {
            match only.kind {
                Kind::String => return only.template_names(source.kotlin).is_empty(),
                Kind::Number | Kind::Char => return true,
                _ if self.is_name(only.text) => return true,
                _ => {}
            }
        }
        is_foreign_constant(source, value)
            || patterns().class_name.is_match(&source.joined(value))
            || source
                .slice(value)
                .iter()
                .any(|token| is_count(token.text) || patterns().escaped.is_match(token.text))
    }
}
