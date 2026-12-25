//! The parts of @formatjs/icu-skeleton-parser 2.1.12 (MIT) that make `parse` throw. The parser reads a number
//! skeleton into tokens, where a malformed token is `INVALID_NUMBER_SKELETON`, then turns the tokens and date
//! patterns into `Intl` options, whose errors (`RangeError`, `Error`, and the `TypeError` Node gives for reading a
//! missing option) escape `parse` with their own text. Only those errors are ported; the options themselves are not.
use super::is_pattern_white_space;

const INVALID: &str = "INVALID_NUMBER_SKELETON";
const MISSING_OPTION: &str = "Cannot read properties of undefined (reading 'replace')";
const MISSING_LENGTH: &str = "Cannot read properties of undefined (reading 'length')";
const MISSING_FIRST: &str = "Cannot read properties of undefined (reading '0')";

/// `parseNumberSkeletonFromString` then `parseNumberSkeleton` on a skeleton after its `::`.
pub fn number(skeleton: &str) -> Result<(), String> {
    if skeleton.is_empty() {
        return Err(INVALID.to_string());
    }
    let mut tokens = Vec::new();
    for token in skeleton.split(is_pattern_white_space).filter(|token| !token.is_empty()) {
        let mut parts = token.split('/');
        let stem = parts.next().unwrap_or_default();
        let options: Vec<&str> = parts.collect();
        if options.iter().any(|option| option.is_empty()) {
            return Err(INVALID.to_string());
        }
        tokens.push((stem, options));
    }
    tokens
        .iter()
        .try_for_each(|(stem, options)| stem_options(stem, options))
        .map_err(str::to_string)
}

fn stem_options(stem: &str, options: &[&str]) -> Result<(), &'static str> {
    match stem {
        "percent" | "%" | "%x100" | "currency" | "group-off" | ",_" | "precision-integer" | "." | "compact-short"
        | "K" => Ok(()),
        "compact-long" | "KK" | "scientific" | "engineering" | "notation-simple" | "unit-width-narrow" => Ok(()),
        "unit-width-short" | "unit-width-full-name" | "unit-width-iso-code" | "scale" | "rounding-mode-floor" => Ok(()),
        "rounding-mode-ceiling" | "rounding-mode-down" | "rounding-mode-up" | "rounding-mode-half-even" => Ok(()),
        "rounding-mode-half-down" | "rounding-mode-half-up" => Ok(()),
        "measure-unit" | "unit" => options.first().map(|_| ()).ok_or(MISSING_OPTION),
        "integer-width" => integer_width(options),
        _ if is_zeros(stem) => Ok(()),
        _ if is_fraction(stem) => fraction(options),
        _ if significant(stem).is_some() => significant_digits(stem),
        _ => concise_notation(stem),
    }
}

fn is_zeros(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte == b'0')
}

fn is_hashes(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte == b'#')
}

/// `^\.(?:(0+)(\*)?|(#+)|(0+)(#+))$`
fn is_fraction(stem: &str) -> bool {
    let Some(rest) = stem.strip_prefix('.') else {
        return false;
    };
    let after = rest.trim_start_matches('0');
    let zeros = after.len() != rest.len();
    (zeros && (after.is_empty() || after == "*" || is_hashes(after))) || is_hashes(rest)
}

/// The `integer-width` option, read with `/(\*)(0+)|(#+)(0+)|(0+)/g`: only `*0...` is supported.
fn integer_width(options: &[&str]) -> Result<(), &'static str> {
    if options.len() > 1 {
        return Err("integer-width stems only accept a single optional option");
    }
    let characters: Vec<char> = options.first().ok_or(MISSING_OPTION)?.chars().collect();
    let mut at = 0;
    while let Some(character) = characters.get(at) {
        match character {
            '*' if characters.get(at + 1) == Some(&'0') => {
                at += 1;
                while characters.get(at) == Some(&'0') {
                    at += 1;
                }
            }
            '#' if characters[at..].iter().find(|next| **next != '#') == Some(&'0') => {
                return Err("We currently do not support maximum integer digits");
            }
            '0' => return Err("We currently do not support exact integer digits"),
            _ => at += 1,
        }
    }
    Ok(())
}

fn fraction(options: &[&str]) -> Result<(), &'static str> {
    if options.len() > 1 {
        return Err("Fraction-precision stems only accept a single optional option");
    }
    match options.first() {
        Some(&"w") | None => Ok(()),
        Some(option) => significant_digits(option),
    }
}

/// How `^(@+)?(\+|#+)?[rs]?$` matches: whether `@` leads, and whether `#` follows; `None` when it does not match.
fn significant(text: &str) -> Option<(bool, bool)> {
    let after_at = text.trim_start_matches('@');
    let leading = after_at.len() != text.len();
    let after_hashes = after_at.trim_start_matches('#');
    let hashes = after_hashes.len() != after_at.len();
    let rest = if hashes {
        after_hashes
    } else {
        after_at.strip_prefix('+').unwrap_or(after_at)
    };
    matches!(rest, "" | "r" | "s").then_some((leading, hashes))
}

/// `parseSignificantPrecision`: its callback reads the `@` group, which is undefined when no `@` leads.
fn significant_digits(text: &str) -> Result<(), &'static str> {
    match significant(text) {
        Some((false, true)) => Err(MISSING_FIRST),
        Some((false, false)) => Err(MISSING_LENGTH),
        _ => Ok(()),
    }
}

/// `parseConciseScientificAndEngineeringStem`: `E` or `EE`, an optional `+!` or `+?`, then zeros only.
fn concise_notation(stem: &str) -> Result<(), &'static str> {
    let Some(rest) = stem.strip_prefix("EE").or_else(|| stem.strip_prefix('E')) else {
        return Ok(());
    };
    let digits = rest
        .strip_prefix("+!")
        .or_else(|| rest.strip_prefix("+?"))
        .unwrap_or(rest);
    if is_zeros(digits) {
        Ok(())
    } else {
        Err("Malformed concise eng/scientific notation")
    }
}

/// `parseDateTimeSkeleton`: the fields its pattern finds outside quotes, in order, and the first one it refuses.
pub fn date_time(pattern: &str) -> Result<(), String> {
    let characters: Vec<char> = pattern.chars().collect();
    let mut quotes_after = vec![0usize; characters.len() + 1];
    for index in (0..characters.len()).rev() {
        quotes_after[index] = quotes_after[index + 1] + usize::from(characters[index] == '\'');
    }
    let mut at = 0;
    while let Some(&first) = characters.get(at) {
        let outside_quotes = quotes_after[at].is_multiple_of(2);
        let Some((letters, most)) = field(first).filter(|_| outside_quotes) else {
            at += 1;
            continue;
        };
        let length = characters[at..]
            .iter()
            .take(most)
            .take_while(|character| letters.contains(**character))
            .count();
        if let Some(refusal) = refusal(first, length) {
            return Err(refusal.to_string());
        }
        at += length;
    }
    Ok(())
}

/// The alternative of the pattern a field starting with `first` matches: its letters and longest run.
fn field(first: char) -> Option<(&'static str, usize)> {
    Some(match first {
        'E' | 'e' | 'c' => ("Eec", 6),
        'G' => ("G", 5),
        'Q' | 'q' => ("Qq", 5),
        'y' | 'Y' | 'u' | 'r' => ("yYur", usize::MAX),
        'U' => ("U", 5),
        'M' | 'L' => ("ML", 5),
        'd' => ("d", 2),
        'D' => ("D", 3),
        'F' => ("F", 1),
        'a' | 'b' | 'B' => ("abB", 5),
        'h' | 'k' | 'H' | 'K' => ("hkHK", 2),
        'w' => ("w", 2),
        'W' => ("W", 1),
        'm' => ("m", 2),
        's' => ("s", 2),
        'z' | 'Z' | 'O' | 'v' | 'V' | 'x' | 'X' => ("zZOvVxX", 4),
        _ => return None,
    })
}

fn refusal(first: char, length: usize) -> Option<&'static str> {
    Some(match first {
        'Y' | 'u' | 'U' | 'r' => "`Y/u/U/r` (year) patterns are not supported, use `y` instead",
        'q' | 'Q' => "`q/Q` (quarter) patterns are not supported",
        'w' | 'W' => "`w/W` (week) patterns are not supported",
        'D' | 'F' => "`D/F/g` (day) patterns are not supported, use `d` instead",
        'e' if length < 4 => "`e..eee` (weekday) patterns are not supported",
        'c' if length < 4 => "`c..ccc` (weekday) patterns are not supported",
        'b' | 'B' => "`b/B` (period) patterns are not supported, use `a` instead",
        'Z' | 'O' | 'v' | 'V' | 'X' | 'x' => "`Z/O/v/V/X/x` (timeZone) patterns are not supported, use `z` instead",
        _ => return None,
    })
}
