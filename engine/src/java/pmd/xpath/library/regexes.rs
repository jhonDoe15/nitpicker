//! XPath's regular expressions, read with the regex crate.
use super::super::eval::Machine;
use super::super::vouched;
use regex::Regex;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

thread_local! {
    static REGEXES: RefCell<FxHashMap<String, Vec<(String, Option<Rc<Regex>>)>>> = RefCell::default();
}

/// An XPath regular expression in the syntax of the regex crate.
pub fn translated(pattern: &str, flags: &str) -> String {
    if flags.contains('q') {
        let prefix = if flags.contains('i') { "(?i)" } else { "" };
        return format!("{prefix}{}", regex::escape(pattern));
    }
    let mut out = String::with_capacity(pattern.len() + 8);
    let kept: String = flags
        .chars()
        .filter(|flag| matches!(flag, 'i' | 's' | 'm' | 'x'))
        .collect();
    if !kept.is_empty() {
        let _ = write!(out, "(?{kept})");
    }
    let mut translation = Translation {
        chars: pattern.chars().collect(),
        at: 0,
        depth: 0,
        dot_is_any: flags.contains('s'),
        out,
    };
    while translation.at < translation.chars.len() {
        translation.step();
        translation.at += 1;
    }
    translation.out
}

struct Translation {
    chars: Vec<char>,
    at: usize,
    /// How many character classes are open.
    depth: usize,
    dot_is_any: bool,
    out: String,
}

impl Translation {
    /// Translates what stands at `at`, which is left on its last character.
    fn step(&mut self) {
        let c = self.chars[self.at];
        let next = self.chars.get(self.at + 1).copied();
        match c {
            '\\' => self.escape(next),
            '[' => self.open_class(next),
            // `.` in XPath matches anything but a line feed or carriage return unless the `s` flag is given.
            '.' if self.depth == 0 && !self.dot_is_any => self.out.push_str("[^\\n\\r]"),
            ']' if self.depth > 0 => {
                self.depth -= 1;
                self.out.push(c);
            }
            '&' | '~' if self.depth > 0 && next == Some(c) => {
                self.out.push('\\');
                self.out.push(c);
            }
            _ => self.out.push(c),
        }
    }

    fn escape(&mut self, next: Option<char>) {
        let Some(next) = next else {
            self.out.push('\\');
            return;
        };
        self.at += 1;
        match next {
            // A word character in XPath is anything but punctuation, separators and control characters: `_` is not one.
            'w' => self.out.push_str("[^\\p{P}\\p{Z}\\p{C}]"),
            'W' => self.out.push_str("[\\p{P}\\p{Z}\\p{C}]"),
            // White space in XPath is space, tab, line feed and carriage return only.
            's' => self.out.push_str("[ \\t\\n\\r]"),
            'S' => self.out.push_str("[^ \\t\\n\\r]"),
            _ => self.out.extend(['\\', next]),
        }
    }

    fn open_class(&mut self, next: Option<char>) {
        let follows_dash = self.at > 0 && self.chars[self.at - 1] == '-';
        if self.depth > 0 && next != Some(':') && !follows_dash {
            self.out.push_str("\\[");
            return;
        }
        self.depth += 1;
        self.out.push('[');
        if next == Some('^') {
            self.out.push('^');
            self.at += 1;
        }
        if self.chars.get(self.at + 1) == Some(&']') {
            self.out.push_str("\\]");
            self.at += 1;
        }
    }
}

fn regex(pattern: &str, flags: &str) -> Option<Rc<Regex>> {
    REGEXES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, known)) = cache
            .get(pattern)
            .and_then(|built| built.iter().find(|(known, _)| known == flags))
        {
            return known.clone();
        }
        let built = Regex::new(&translated(pattern, flags)).ok().map(Rc::new);
        cache
            .entry(pattern.to_string())
            .or_default()
            .push((flags.to_string(), built.clone()));
        built
    })
}

/// An XPath replacement string in the syntax of the regex crate.
pub fn replacement(written: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = written.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' if at + 1 < chars.len() => {
                at += 1;
                if chars[at] == '$' {
                    out.push_str("$$");
                } else {
                    out.push(chars[at]);
                }
            }
            '$' if chars.get(at + 1).is_some_and(char::is_ascii_digit) => {
                let _ = write!(out, "${{{}}}", chars[at + 1]);
                at += 1;
            }
            other => out.push(other),
        }
        at += 1;
    }
    out
}

impl Machine<'_, '_> {
    /// `regex`, after noting on a watched (vouched) rule whether the pattern uses syntax only XPath has.
    pub fn vetted_regex(&self, pattern: &str, flags: &str) -> Option<Rc<Regex>> {
        if let Some(seen) = self.seen.borrow_mut().as_mut()
            && seen.regex.is_none()
        {
            seen.regex = vouched::regex_outside(pattern, flags);
        }
        regex(pattern, flags)
    }

    /// A pattern the machine cannot read: the rule fails, and a watched rule is handed back instead.
    pub fn unread_regex(&self, pattern: &str) {
        let reason = format!("regular expression not understood: {pattern}");
        if let Some(seen) = self.seen.borrow_mut().as_mut() {
            seen.regex.get_or_insert_with(|| reason.clone());
        }
        self.fail(|| reason);
    }
}
