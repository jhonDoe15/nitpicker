//! The case checks of the rule on UTF-16 code units, as JavaScript compares `name[i]` with its upper or lower case,
//! and whether a name needs quotes to be a property key.
use oxc_syntax::identifier::{is_identifier_part, is_identifier_start};

fn single(unit: u16) -> Option<char> {
    char::from_u32(u32::from(unit))
}

fn upper_of(unit: u16) -> String {
    single(unit).map_or_else(
        || String::from_utf16_lossy(&[unit]),
        |character| character.to_uppercase().collect(),
    )
}

fn lower_of(unit: u16) -> String {
    single(unit).map_or_else(
        || String::from_utf16_lossy(&[unit]),
        |character| character.to_lowercase().collect(),
    )
}

/// `name[at] === name[at].toUpperCase()`; a lone surrogate half is its own upper case.
fn is_own_upper(unit: u16) -> bool {
    single(unit).is_none_or(|character| upper_of(unit) == character.to_string())
}

fn is_own_lower(unit: u16) -> bool {
    single(unit).is_none_or(|character| lower_of(unit) == character.to_string())
}

fn is_uppercase_char(unit: u16) -> bool {
    is_own_upper(unit) && !is_own_lower(unit)
}

const UNDERSCORE: u16 = b'_' as u16;

fn has_strict_camel_humps(name: &[u16], mut upper: bool) -> bool {
    if name.first() == Some(&UNDERSCORE) {
        return false;
    }
    for unit in &name[1..] {
        if *unit == UNDERSCORE {
            return false;
        }
        if upper == is_uppercase_char(*unit) {
            if upper {
                return false;
            }
        } else {
            upper = !upper;
        }
    }
    true
}

fn valid_underscores(name: &[u16]) -> bool {
    if name.first() == Some(&UNDERSCORE) {
        return false;
    }
    let mut was = false;
    for unit in &name[1..] {
        if *unit == UNDERSCORE {
            if was {
                return false;
            }
            was = true;
        } else {
            was = false;
        }
    }
    !was
}

fn whole(name: &[u16], case: fn(&str) -> String) -> bool {
    let text = String::from_utf16_lossy(name);
    case(&text) == text
}

/// The check of a format by its index in `FORMATS`.
pub fn matches(format: usize, name: &[u16]) -> bool {
    if name.is_empty() {
        return true;
    }
    let first = name[0];
    let has_underscore = name.contains(&UNDERSCORE);
    match format {
        0 => is_own_lower(first) && !has_underscore,
        1 => is_own_lower(first) && has_strict_camel_humps(name, false),
        2 => is_own_upper(first) && !has_underscore,
        3 => is_own_upper(first) && has_strict_camel_humps(name, true),
        4 => whole(name, str::to_lowercase) && valid_underscores(name),
        _ => whole(name, str::to_uppercase) && valid_underscores(name),
    }
}

/// Letters newer than the Unicode tables of TypeScript's scanner, which it does not take as identifier characters.
const NEWER_LETTERS: [(u16, u16); 15] = [
    (0x0558, 0x0558),
    (0x058B, 0x058C),
    (0x088F, 0x088F),
    (0x0C5C, 0x0C5C),
    (0x0CDC, 0x0CDC),
    (0x1C89, 0x1C8A),
    (0x208F, 0x208F),
    (0x209D, 0x209F),
    (0xA7CB, 0xA7CF),
    (0xA7D2, 0xA7D2),
    (0xA7D4, 0xA7D4),
    (0xA7DA, 0xA7DD),
    (0xA7E2, 0xA7E2),
    (0xA7F1, 0xA7F1),
    (0xAB6C, 0xAB6D),
];
const NEWER_MARKS: [(u16, u16); 4] = [(0x05C8, 0x05C9), (0x0897, 0x0897), (0x0B53, 0x0B54), (0x1ACF, 0x1AF0)];

fn is_newer(unit: u16, ranges: &[(u16, u16)]) -> bool {
    ranges.iter().any(|(low, high)| (*low..=*high).contains(&unit))
}

fn starts(unit: u16) -> bool {
    !is_newer(unit, &NEWER_LETTERS) && single(unit).is_some_and(is_identifier_start)
}

fn continues(unit: u16) -> bool {
    !is_newer(unit, &NEWER_LETTERS) && !is_newer(unit, &NEWER_MARKS) && single(unit).is_some_and(is_identifier_part)
}

/// `requiresQuoting(name)` with the latest language version: each UTF-16 unit must start or continue an identifier.
pub fn requires_quoting(name: &[u16]) -> bool {
    let Some((first, rest)) = name.split_first() else {
        return true;
    };
    !starts(*first) || !rest.iter().all(|unit| continues(*unit))
}
