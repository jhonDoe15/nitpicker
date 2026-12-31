//! The words a rule cannot do without: a file that holds none of them gives the rule nothing to report, so the rule does
//! not run on it. One scan of the text finds the words of every rule. The scan ignores case and word borders, so a word
//! may be found where the rule would not see it, never the other way round.
//!
//! A test build runs the rules anyway and stops at a finding of a rule that its words would have left out;
//! `--debug rule-gates=check` names such findings on stderr.
use super::{Reported, Rule, known};
use crate::engine::finding::Finding;
use crate::engine::settings;
use aho_corasick::{AhoCorasick, AhoCorasickBuilder, AhoCorasickKind};
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::sync::LazyLock;

/// Every group must have a word in the file.
type Needs = &'static [&'static [&'static str]];

/// What a rule needs, by name. A rule belongs here only when every way to a finding passes one of the words in the file
/// itself, not in a file it imports or in the options of the rule. A function that several names share is left out only
/// when each of them is.
mod words;

static GATES: LazyLock<Gates> = LazyLock::new(Gates::of_all);

struct Gates {
    scanner: AhoCorasick,
    size: usize,
    /// By rule function: for each of its names, the groups of word numbers that name needs.
    rules: FxHashMap<usize, Vec<Vec<Vec<usize>>>>,
}

impl Gates {
    fn of_all() -> Gates {
        let needs: FxHashMap<&str, Needs> = words::TABLES.iter().copied().flatten().copied().collect();
        let mut numbers: FxHashMap<&'static str, usize> = FxHashMap::default();
        let mut words: Vec<&'static str> = Vec::new();
        let mut rules: FxHashMap<usize, Option<Vec<Vec<Vec<usize>>>>> = FxHashMap::default();
        for (name, rule) in known() {
            let entry = rules.entry(rule as usize).or_insert_with(|| Some(Vec::new()));
            let Some(needed) = needs.get(name) else {
                *entry = None;
                continue;
            };
            let Some(names) = entry else { continue };
            let mut numbered = |word: &&'static str| {
                *numbers.entry(word).or_insert_with(|| {
                    words.push(word);
                    words.len() - 1
                })
            };
            names.push(
                needed
                    .iter()
                    .map(|group| group.iter().map(&mut numbered).collect())
                    .collect(),
            );
        }
        let scanner = AhoCorasickBuilder::new()
            .ascii_case_insensitive(true)
            .kind(Some(AhoCorasickKind::DFA))
            .build(&words)
            .expect("the words of the rules");
        Gates {
            scanner,
            size: words.len(),
            rules: rules
                .into_iter()
                .filter_map(|(rule, names)| Some((rule, names?)))
                .collect(),
        }
    }
}

/// The words a file holds.
pub struct Present(Option<Vec<bool>>);

impl Present {
    pub fn of(text: &str) -> Present {
        let Some(spelled) = spelled(text) else {
            return Present(None);
        };
        let mut found = vec![false; GATES.size];
        for text in [Some(text), spelled.as_deref()].into_iter().flatten() {
            for hit in GATES.scanner.find_overlapping_iter(text) {
                found[hit.pattern().as_usize()] = true;
            }
        }
        Present(Some(found))
    }

    /// Whether the rule may have something to report.
    pub fn allows(&self, rule: Rule) -> bool {
        let (Some(found), Some(names)) = (&self.0, GATES.rules.get(&(rule as usize))) else {
            return true;
        };
        names
            .iter()
            .any(|groups| groups.iter().all(|group| group.iter().any(|word| found[*word])))
    }
}

/// Whether a rule that the words leave out runs all the same, to find words that leave out too much.
pub fn is_checked() -> bool {
    cfg!(test) || settings::debug_value("rule-gates") == Some("check")
}

/// Stops at a finding of a rule that the words leave out.
pub fn none_of(findings: &[Reported]) {
    if let Some(found) = findings.first() {
        let Finding { file, line, rule, .. } = &found.finding;
        eprintln!("the words of {rule} leave out its finding at {file}:{line}");
        assert!(
            !cfg!(test),
            "the words of {rule} leave out its finding at {file}:{line}"
        );
    }
}

/// The text as a string reads where a backslash stands before a letter for no reason (`s\etTimeout`), when there is one.
/// `None` when an escape or a character reference may stand for a letter, which no scan of the text can find.
#[expect(clippy::option_option, reason = "no answer and no second text are different things")]
fn spelled(text: &str) -> Option<Option<Cow<'_, str>>> {
    let bytes = text.as_bytes();
    let mut kept = String::new();
    let mut from = 0;
    // A regular expression that ignores case takes the long s for an s and the Kelvin sign for a k.
    if ["&#", "\u{17f}", "\u{212a}"]
        .iter()
        .any(|hidden| memchr::memmem::find(bytes, hidden.as_bytes()).is_some())
    {
        return None;
    }
    let mut next = 0;
    while let Some(at) = memchr::memchr(b'\\', &bytes[next..]).map(|at| at + next) {
        let after = bytes.get(at + 1).copied().unwrap_or(b' ');
        next = at + 2;
        match after {
            b'x' | b'u' if !is_control(&bytes[next..], after == b'u') => return None,
            b'1'..=b'7' => return None,
            b'\r' | b'\n' => {
                kept.push_str(&text[from..at]);
                from = at + if bytes[at + 1..].starts_with(b"\r\n") { 3 } else { 2 };
                next = from;
            }
            letter if letter.is_ascii_alphabetic() && !b"nrtbfvxu".contains(&letter) => {
                kept.push_str(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
        if next >= bytes.len() {
            break;
        }
    }
    if from == 0 {
        return Some(None);
    }
    kept.push_str(&text[from..]);
    Some(Some(Cow::Owned(kept)))
}

/// Whether the digits after `\x` or `\u` name a character no word has: a control character, or one beyond ASCII.
fn is_control(digits: &[u8], long: bool) -> bool {
    let wide = if long { 4 } else { 2 };
    let braced = long && digits.first() == Some(&b'{');
    let digits = if braced {
        digits[1..].split(|byte| *byte == b'}').next().unwrap_or_default()
    } else {
        digits.get(..wide).unwrap_or_default()
    };
    let code = std::str::from_utf8(digits)
        .ok()
        .and_then(|digits| u32::from_str_radix(digits, 16).ok());
    code.is_some_and(|code| !(0x20..0x7f).contains(&code))
}

#[cfg(test)]
mod tests {
    use super::{Present, spelled};

    #[test]
    fn a_word_is_found_however_a_string_spells_it() {
        assert_eq!(
            spelled("a\\n\\w \\x1b \\u00e9"),
            Some(Some("a\\nw \\x1b \\u00e9".into()))
        );
        assert_eq!(spelled("se\\tTimeout"), Some(None));
        assert_eq!(spelled("se\\\ntTimeout\\"), Some(Some("setTimeout\\".into())));
        for hidden in [
            "\\u0073et",
            "\\u{73}et",
            "\\x73et",
            "\\163et",
            "&#115;et",
            "\\u12",
            "\u{17f}et",
        ] {
            assert_eq!(spelled(hidden), None, "{hidden}");
        }
    }

    #[test]
    fn a_rule_without_words_always_runs() {
        assert!(Present::of("").allows(|_| {}));
    }
}
