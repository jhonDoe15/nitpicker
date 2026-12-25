//! The validator typescript-eslint builds for each selector: the first config whose filter and modifiers fit the
//! name decides, and the name is trimmed of underscores and affixes before its format is checked.
use super::formats;
use super::options::{Config, FORMATS, Underscore, modifier};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::strings::Halves;
use oxc_syntax::number::ToJsString;

pub struct Problem {
    pub message: String,
}

/// `selectorTypeToMessageString`: `classProperty` as `Class Property`.
fn type_text(selector: &str) -> String {
    let mut text = String::new();
    for (at, character) in selector.chars().enumerate() {
        if character.is_ascii_uppercase() {
            text.push(' ');
        }
        text.push(if at == 0 {
            character.to_ascii_uppercase()
        } else {
            character
        });
    }
    text
}

/// The name the rule checks: an identifier's name, or `${node.value}` of any other key.
pub fn original_name(node: Node) -> Vec<u16> {
    if node.is("Identifier") || node.is("PrivateIdentifier") {
        return node.name().unwrap_or_default().encode_utf16().collect();
    }
    if !node.is("Literal") {
        return "undefined".encode_utf16().collect();
    }
    if let Some(digits) = node.text("bigint") {
        return digits.encode_utf16().collect();
    }
    if let Some(regex) = node.node("regex") {
        let text = format!(
            "/{}/{}",
            regex.text("pattern").unwrap_or_default(),
            regex.text("flags").unwrap_or_default()
        );
        return text.encode_utf16().collect();
    }
    let text = match node.get("value") {
        value @ Value::Text(..) => return node.view.utf16(value).unwrap_or_default(),
        Value::Number(number) => number.to_js_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => "null".to_string(),
    };
    text.encode_utf16().collect()
}

fn starts(name: &[u16], prefix: &[u16]) -> bool {
    name.starts_with(prefix)
}

const ONE: &[u16] = &[b'_' as u16];
const TWO: &[u16] = &[b'_' as u16, b'_' as u16];

struct Check<'c> {
    halves: Halves,
    kind: String,
    original: Vec<u16>,
    config: &'c Config,
}

impl Check<'_> {
    /// The name as the report writes it, a lone surrogate half kept as the file's stand-in for it.
    fn text(&self, units: &[u16]) -> String {
        self.halves.from_units(units.iter().copied())
    }

    fn underscore_problem(&self, id: &str, count: &str, position: &str) -> Problem {
        let name = self.text(&self.original);
        let message = match id {
            "unexpected" => format!("{} name `{name}` must not have a {position} underscore.", self.kind),
            _ => format!(
                "{} name `{name}` must have {count} {position} underscore(s).",
                self.kind
            ),
        };
        Problem { message }
    }

    fn underscore(&self, leading: bool, name: Vec<u16>) -> Result<Vec<u16>, Problem> {
        let option = if leading {
            self.config.leading
        } else {
            self.config.trailing
        };
        let Some(option) = option else { return Ok(name) };
        let position = if leading { "leading" } else { "trailing" };
        let has = |affix: &[u16]| {
            if leading {
                name.starts_with(affix)
            } else {
                name.ends_with(affix)
            }
        };
        let trim = |count: usize| {
            if leading {
                name[count..].to_vec()
            } else {
                name[..name.len() - count].to_vec()
            }
        };
        match option {
            Underscore::Allow => Ok(if has(ONE) { trim(1) } else { name.clone() }),
            Underscore::AllowDouble => Ok(if has(TWO) { trim(2) } else { name.clone() }),
            Underscore::AllowSingleOrDouble => Ok(if has(TWO) {
                trim(2)
            } else if has(ONE) {
                trim(1)
            } else {
                name.clone()
            }),
            Underscore::Forbid if has(ONE) => Err(self.underscore_problem("unexpected", "one", position)),
            Underscore::Forbid => Ok(name.clone()),
            Underscore::Require if has(ONE) => Ok(trim(1)),
            Underscore::Require => Err(self.underscore_problem("missing", "one", position)),
            Underscore::RequireDouble if has(TWO) => Ok(trim(2)),
            Underscore::RequireDouble => Err(self.underscore_problem("missing", "two", position)),
        }
    }

    fn affix(&self, prefix: bool, name: Vec<u16>) -> Result<Vec<u16>, Problem> {
        let Some(affixes) = (if prefix {
            &self.config.prefix
        } else {
            &self.config.suffix
        }) else {
            return Ok(name);
        };
        for affix in affixes {
            let affix: Vec<u16> = affix.encode_utf16().collect();
            if prefix && starts(&name, &affix) {
                return Ok(name[affix.len()..].to_vec());
            }
            if !prefix && name.ends_with(&affix) {
                return Ok(name[..name.len() - affix.len()].to_vec());
            }
        }
        let position = if prefix { "prefix" } else { "suffix" };
        let message = format!(
            "{} name `{}` must have one of the following {position}es: {}",
            self.kind,
            self.text(&self.original),
            affixes.join(", ")
        );
        Err(Problem { message })
    }

    fn custom(&self, name: &[u16]) -> Result<(), Problem> {
        let Some(custom) = &self.config.custom else {
            return Ok(());
        };
        let result = custom.test(name);
        if (custom.matches == Some(true) && result) || (custom.matches != Some(true) && !result) {
            return Ok(());
        }
        let wording = match custom.matches {
            Some(true) => "match",
            Some(false) => "not match",
            None => "null",
        };
        let message = format!(
            "{} name `{}` must {wording} the RegExp: /{}/u",
            self.kind,
            self.text(&self.original),
            regex_source(&custom.source)
        );
        Err(Problem { message })
    }

    fn format(&self, name: &[u16], modifiers: u32) -> Result<(), Problem> {
        let Some(formats) = self.config.format.as_ref().filter(|formats| !formats.is_empty()) else {
            return Ok(());
        };
        if modifiers & modifier("requiresQuotes") == 0 && formats.iter().any(|format| formats::matches(*format, name)) {
            return Ok(());
        }
        let listed: Vec<&str> = formats.iter().map(|format| FORMATS[*format]).collect();
        let message = if name == self.original.as_slice() {
            format!(
                "{} name `{}` must match one of the following formats: {}",
                self.kind,
                self.text(&self.original),
                listed.join(", ")
            )
        } else {
            format!(
                "{} name `{}` trimmed as `{}` must match one of the following formats: {}",
                self.kind,
                self.text(&self.original),
                self.text(name),
                listed.join(", ")
            )
        };
        Err(Problem { message })
    }

    fn run(&self, modifiers: u32) -> Result<(), Problem> {
        let name = self.underscore(true, self.original.clone())?;
        let name = self.underscore(false, name)?;
        let name = self.affix(true, name)?;
        let name = self.affix(false, name)?;
        self.custom(&name)?;
        self.format(&name, modifiers)
    }
}

/// `RegExp.prototype.source` of a pattern: forward slashes outside a class and line breaks escaped, `(?:)` if empty.
fn regex_source(pattern: &str) -> String {
    if pattern.is_empty() {
        return "(?:)".into();
    }
    let mut source = String::new();
    let (mut escaped, mut in_class) = (false, false);
    for character in pattern.chars() {
        match character {
            '\n' => source.push_str("\\n"),
            '\r' => source.push_str("\\r"),
            '\u{2028}' => source.push_str("\\u2028"),
            '\u{2029}' => source.push_str("\\u2029"),
            '/' if !escaped && !in_class => source.push_str("\\/"),
            _ => source.push(character),
        }
        if !escaped {
            in_class = match character {
                '[' => true,
                ']' => false,
                _ => in_class,
            };
        }
        escaped = !escaped && character == '\\';
    }
    source
}

/// What the selector's validator reports for a name with these modifiers, if anything.
pub fn validate(selector: &str, configs: &[&Config], node: Node, modifiers: u32) -> Option<Problem> {
    let original = original_name(node);
    for config in configs {
        if config.filter.as_ref().map(|filter| Some(filter.test(&original)))
            != config.filter.as_ref().map(|filter| filter.matches)
        {
            continue;
        }
        if config
            .modifiers
            .as_ref()
            .is_some_and(|wanted| wanted.iter().any(|bit| modifiers & bit == 0))
        {
            continue;
        }
        let check = Check {
            halves: node.view.halves,
            kind: type_text(selector),
            original,
            config,
        };
        return check.run(modifiers).err();
    }
    None
}
