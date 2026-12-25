//! Whether JavaScript reads a `java.util.regex.Pattern` text as Java does (#4047), so REDOS may take the verdict of
//! the JavaScript backtracking check for it. An allow list, gone through construct by construct against the Pattern
//! documentation; everything not on it keeps FindSecBugs' verdict.
//!
//! Allowed through:
//! - characters: an ASCII literal that is no metacharacter; `\t \n \r \f`; `\xhh` and `\uhhhh` up to `7F`; a
//!   backslash before ASCII punctuation (`\.`, `\\`, `\/`, ..). Above ASCII the two part ways: Java matches code
//!   points and the check, without the `u` flag, UTF-16 units, so a quantifier after an astral character or a
//!   surrogate escape covers half of it in JavaScript; case and class semantics past ASCII are not shown to agree.
//! - classes: `[..]` and `[^..]` of those characters, ranges, and `\d \D \w \W`, ASCII in both without flags.
//! - boundaries: `^` and `$`.
//! - quantifiers: `* + ?`, `{n}`, `{n,}` and `{n,m}`, greedy or lazy (a `?` after).
//! - groups: `( )`, `(?: )`, `(?= )`, `(?! )`, `(?<= )`, `(?<! )` and `(?<name> )`; alternation `|`.
//!
//! Not allowed, as the two engines read them differently: any character above ASCII, written or escaped; octal `\0n`, `\x{h..h}`, `\a \e \cX \N{..}`, back
//! references; `\s \S` (Java's set is ASCII, JavaScript's adds Unicode spaces) and `\b` (a backspace in a JavaScript
//! class); `\p{..} \h \H \v \V \R \X`; a leading `]` in a class, a nested class, `&&`; `\b \B \A \z \Z \G`;
//! possessive quantifiers and a `{` or `}` that is no quantifier; inline flags (`(?i)`, `(?x)` and so comments mode,
//! `(?idmsux-idmsux: )`) and atomic groups `(?> )`; quotation `\Q..\E`.

const CHARACTER_ESCAPES: &str = "tnrf";
const CLASS_ESCAPES: &str = "dDwW";
const QUANTIFIERS: &str = "*+?{";

/// Whether every construct of the text is on the allow list above.
pub fn read_alike(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let (mut at, mut in_class) = (0, false);
    while at < chars.len() {
        let (step, quantifier) = match chars[at] {
            '\\' => (escape(&chars, at), false),
            '[' if in_class => (None, false),
            '&' if in_class && chars.get(at + 1) == Some(&'&') => (None, false),
            ']' if in_class => {
                in_class = false;
                (Some(1), false)
            }
            literal if in_class => (literal.is_ascii().then_some(1), false),
            '[' => {
                in_class = true;
                let first = at + 1 + usize::from(chars.get(at + 1) == Some(&'^'));
                ((chars.get(first) != Some(&']')).then_some(first - at), false)
            }
            '(' => (group(&chars, at), false),
            '{' => (braces(&chars, at), true),
            '}' => (None, false),
            '*' | '+' | '?' => (Some(1), true),
            literal => (literal.is_ascii().then_some(1), false),
        };
        let Some(step) = step else { return false };
        at += step;
        if quantifier {
            at += usize::from(chars.get(at) == Some(&'?'));
            if chars.get(at).is_some_and(|next| QUANTIFIERS.contains(*next)) {
                return false;
            }
        }
    }
    !in_class
}

/// The length of an allowed escape at `at`.
fn escape(chars: &[char], at: usize) -> Option<usize> {
    let next = *chars.get(at + 1)?;
    let ascii = |count: usize| {
        let digits: String = chars.get(at + 2..at + 2 + count)?.iter().collect();
        u32::from_str_radix(&digits, 16)
            .ok()
            .filter(|code| *code <= 0x7F && digits.chars().all(|digit| digit.is_ascii_hexdigit()))
            .map(|_| count + 2)
    };
    match next {
        _ if next.is_ascii_punctuation() || CHARACTER_ESCAPES.contains(next) || CLASS_ESCAPES.contains(next) => Some(2),
        'x' => ascii(2),
        'u' => ascii(4),
        _ => None,
    }
}

/// The length of an allowed group opening at `at`.
fn group(chars: &[char], at: usize) -> Option<usize> {
    if chars.get(at + 1) != Some(&'?') {
        return Some(1);
    }
    match (chars.get(at + 2)?, chars.get(at + 3)) {
        (':' | '=' | '!', _) => Some(3),
        ('<', Some('=' | '!')) => Some(4),
        ('<', Some(first)) if first.is_ascii_alphabetic() => {
            let name = chars[at + 3..]
                .iter()
                .take_while(|char| char.is_ascii_alphanumeric())
                .count();
            (chars.get(at + 3 + name) == Some(&'>')).then_some(name + 4)
        }
        _ => None,
    }
}

/// The length of a `{n}`, `{n,}` or `{n,m}` quantifier at `at`.
fn braces(chars: &[char], at: usize) -> Option<usize> {
    let digits = |from: usize| {
        chars
            .get(from..)
            .map_or(0, |rest| rest.iter().take_while(|char| char.is_ascii_digit()).count())
    };
    let mut end = at + 1 + digits(at + 1);
    if end == at + 1 {
        return None;
    }
    if chars.get(end) == Some(&',') {
        end += 1 + digits(end + 1);
    }
    (chars.get(end) == Some(&'}')).then_some(end + 1 - at)
}

#[cfg(test)]
mod tests {
    use super::read_alike;

    #[test]
    fn only_the_listed_constructs_are_read_alike() {
        let alike = [
            r"^([a-z.]+\.)+[a-z]+$",
            r"(a&&b+)+",
            r"[^\d\w-]+\t\x2E\u002e\x7f\/",
            r"(?:[a-z]+)(?<word2>x)(?=y)(?!z)(?<=a)(?<!b)|c",
            "a{2}b{2,}c{2,5}?d*?e+?f??",
        ];
        for text in alike {
            assert!(read_alike(text), "{text}");
        }
        let different = [
            r"(\p{Alpha}+)+",
            "([a-z[0-9]]+)+",
            "([a-z&&[^q]]+)+",
            "(?i)([a-z]+[A-Z]+)+",
            "(?>[a-z]+)+",
            r"^([a-z]+\0056?)+$",
            r"^([a-z]+\x{2E}?)+$",
            "^([]a-z]+)+$",
            "[^]a]",
            r"\s+",
            r"\bx",
            r"(a)\1",
            r"\Qa\E",
            r"\xg1",
            r"\u12",
            r"\x+1",
            r"\x80",
            r"\u00e9",
            r"\uD83C\uDF35",
            "é",
            "[é]",
            "🌵?",
            r"^([a-z]+\uD83C\uDF35?)*[a-z]+$",
            "a++",
            "a{2}+",
            "a+?+",
            "a{,2}",
            "a{2",
            "a}",
            "(?<1>x)",
            "(?<ab",
            "(?",
            r"a\",
            "[a-z",
        ];
        for text in different {
            assert!(!read_alike(text), "{text}");
        }
    }
}
