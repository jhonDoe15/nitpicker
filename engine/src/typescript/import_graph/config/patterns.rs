//! The regular expressions of a cruise, each compiled once and asked once about a text. Most of them hold nothing that
//! JavaScript and the `regex` crate read differently on an ASCII text of one line, and those match in linear time.
use crate::typescript::js_regex::JsRegex;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Escapes that mean the same to both on such a text.
const SHARED_ESCAPES: &str = "dDwWsSbB";

pub struct Pattern {
    source: String,
    linear: Option<regex::Regex>,
    script: OnceLock<Option<JsRegex>>,
    known: Mutex<HashMap<String, bool>>,
}

/// Whether both read `source` alike: no lookaround or other `(?` than `(?:`, no reference to a group, no letter escape
/// but the shared ones, no brace or bracket that one of them takes as text, and no set operation in a class.
fn is_shared(source: &str) -> bool {
    let mut letters = source.chars().peekable();
    let mut in_class = false;
    let mut last = ' ';
    while let Some(letter) = letters.next() {
        let fits = match letter {
            '\\' => letters.next().is_some_and(|next| {
                (next.is_ascii_punctuation() && !"<>".contains(next)) || (!in_class && SHARED_ESCAPES.contains(next))
            }),
            '[' if in_class => false,
            '[' => {
                in_class = true;
                letters.next_if_eq(&'^');
                letters.peek() != Some(&']')
            }
            ']' if in_class => {
                in_class = false;
                true
            }
            '&' | '~' | '-' if in_class => last != letter,
            '(' if !in_class && letters.peek() == Some(&'?') => {
                letters.next();
                letters.next() == Some(':')
            }
            '{' | '}' | ']' => in_class,
            _ => letter.is_ascii(),
        };
        if !fits {
            return false;
        }
        last = letter;
    }
    !in_class
}

impl Pattern {
    pub fn new(source: &str) -> Pattern {
        Pattern {
            source: source.to_string(),
            linear: is_shared(source).then(|| regex::Regex::new(source).ok()).flatten(),
            script: OnceLock::new(),
            known: Mutex::default(),
        }
    }

    fn script(&self) -> Result<&JsRegex, String> {
        let script = self.script.get_or_init(|| JsRegex::new(&self.source, ""));
        script
            .as_ref()
            .ok_or_else(|| format!("the engine cannot match the pattern {:?}", self.source))
    }

    fn too_long(&self, text: &str) -> String {
        format!("matching {:?} on {text:?} takes too long", self.source)
    }

    /// `new RegExp(source).test(text)`.
    pub fn test(&self, text: &str) -> Result<bool, String> {
        if let Some(known) = self.known.lock().expect("known texts").get(text) {
            return Ok(*known);
        }
        let found = match &self.linear {
            Some(linear) if text.is_ascii() && !text.contains(['\n', '\r']) => linear.is_match(text),
            _ => {
                let units: Vec<u16> = text.encode_utf16().collect();
                self.script()?.test(&units).ok_or_else(|| self.too_long(text))?
            }
        };
        self.known.lock().expect("known texts").insert(text.to_string(), found);
        Ok(found)
    }

    /// What the whole pattern and its groups took, as dependency-cruiser hands them on: nothing for a pattern without
    /// groups, and no place for a group that took no part.
    pub fn groups(&self, text: &str) -> Result<Vec<String>, String> {
        if !self.source.contains('(') {
            return Ok(Vec::new());
        }
        let script = self.script()?;
        if script.groups() == 0 {
            return Ok(Vec::new());
        }
        let found = script.exec(text).ok_or_else(|| self.too_long(text))?;
        Ok(found.unwrap_or_default())
    }
}

/// Every pattern of a run by its text: a rule that names a group of its `from` makes one per value of the group.
#[derive(Default)]
pub struct Patterns(Mutex<HashMap<String, Arc<Pattern>>>);

impl Patterns {
    pub fn of(&self, source: &str) -> Arc<Pattern> {
        let mut known = self.0.lock().expect("patterns");
        if let Some(known) = known.get(source) {
            return Arc::clone(known);
        }
        let pattern = Arc::new(Pattern::new(source));
        known.insert(source.to_string(), Arc::clone(&pattern));
        pattern
    }

    pub fn test(&self, source: &str, text: &str) -> Result<bool, String> {
        self.of(source).test(text)
    }
}

/// `pattern.replaceAll(name, value)`, in which `$` has a meaning of its own in `value`.
fn replaced(pattern: &str, name: &str, value: &str) -> String {
    let mut whole = String::new();
    let mut done = 0;
    for (at, _) in pattern.match_indices(name) {
        whole.push_str(&pattern[done..at]);
        done = at + name.len();
        let mut rest = value;
        while let Some(dollar) = rest.find('$') {
            whole.push_str(&rest[..dollar]);
            let (text, used) = match rest.as_bytes().get(dollar + 1) {
                Some(b'$') => ("$", 2),
                Some(b'&') => (name, 2),
                Some(b'`') => (&pattern[..at], 2),
                Some(b'\'') => (&pattern[done..], 2),
                _ => ("$", 1),
            };
            whole.push_str(text);
            rest = &rest[dollar + used..];
        }
        whole.push_str(rest);
    }
    whole.push_str(&pattern[done..]);
    whole
}

/// `pattern` with `$0`, `$1` and so on replaced by what the groups took.
pub fn with_groups(pattern: &str, groups: &[String]) -> String {
    let mut whole = pattern.to_string();
    for (index, group) in groups.iter().enumerate() {
        if whole.contains('$') {
            whole = replaced(&whole, &format!("${index}"), group);
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::{Pattern, is_shared, replaced, with_groups};

    #[test]
    fn a_pattern_that_both_read_alike_is_matched_in_linear_time() {
        for source in [
            "^(?:src|lib)/[^/]*\\.ts$",
            "a{2}",
            "(?!a)b",
            "[a&&b]",
            "[[a]",
            "\\p{L}",
            "(a)\\1",
            "[]a]",
        ] {
            assert_eq!(is_shared(source), source.starts_with('^'), "{source}");
        }
        assert!(Pattern::new("\\.(?:test|spec)\\.[cm]?[jt]sx?$").linear.is_some());
    }

    #[test]
    fn both_ways_give_one_answer() {
        for (source, text, wanted) in [
            ("^src/(?!index)", "src/index.ts", false),
            ("^src/(?!index)", "src/a.ts", true),
            ("[^/]+\\.ts$", "src/ä.ts", true),
            (".ts$", "src/a\nts", false),
        ] {
            assert_eq!(Pattern::new(source).test(text), Ok(wanted), "{source} {text}");
        }
        assert!(Pattern::new("(").test("a").is_err());
    }

    #[test]
    fn groups_stand_for_what_the_source_matched() {
        let groups = Pattern::new("^languages/([^/]+)/")
            .groups("languages/go/a.mts")
            .expect("groups");
        assert_eq!(with_groups("^languages/$1/", &groups), "^languages/go/");
        assert!(
            Pattern::new("^languages/")
                .groups("languages/go")
                .expect("none")
                .is_empty()
        );
        assert!(Pattern::new("^(a)").groups("b").expect("none").is_empty());
        assert_eq!(with_groups("a$1", &[]), "a$1");
    }

    #[test]
    fn a_dollar_in_a_value_reads_as_in_replace_all() {
        assert_eq!(replaced("^x/$1/y", "$1", "$special"), "^x/$special/y");
        assert_eq!(replaced("^x/$1/y", "$1", "a$$b"), "^x/a$b/y");
        assert_eq!(replaced("^x/$1/y", "$1", "$&"), "^x/$1/y");
        assert_eq!(replaced("x$1y", "$1", "$`$'"), "xxyy");
    }
}
