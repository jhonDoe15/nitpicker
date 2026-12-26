//! JSON string bodies decoded where serde cannot keep them (lone surrogate escapes), and typescript-estree's test
//! of the escapes in a template.
use crate::typescript::strings::Halves;

/// Decodes a JSON-escaped string body into UTF-16 units; unpaired surrogate escapes survive.
pub(super) fn unescape_utf16(raw: &str) -> Option<Vec<u16>> {
    let mut units = Vec::with_capacity(raw.len());
    let mut characters = raw.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            let mut buffer = [0; 2];
            units.extend_from_slice(character.encode_utf16(&mut buffer));
            continue;
        }
        let unit = match characters.next()? {
            'n' => 0x0a,
            't' => 0x09,
            'r' => 0x0d,
            'b' => 0x08,
            'f' => 0x0c,
            'u' => u16::from_str_radix(&characters.by_ref().take(4).collect::<String>(), 16).ok()?,
            other => other as u16,
        };
        units.push(unit);
    }
    Some(units)
}

/// Fallback for strings serde rejects (a lone surrogate escape): each unpaired surrogate is kept as the file's
/// stand-in for it, so two strings with the same lone half compare equal and a message quoting one writes it back.
pub(super) fn kept_unescape(raw: &str, halves: Halves) -> Option<String> {
    unescape_utf16(raw).map(|units| halves.from_units(units.into_iter()))
}

/// typescript-estree's test of a tagged template part: `\u` must be followed by four hexadecimal digits or a brace,
/// `\x` by two hexadecimal digits, wherever they appear (also after a backslash that is itself escaped).
pub(super) fn has_valid_escapes(raw: &str) -> bool {
    let units: Vec<char> = raw.chars().collect();
    let hex = |at: usize, count: usize| {
        units.len() >= at + count && units[at..at + count].iter().all(char::is_ascii_hexdigit)
    };
    !(0..units.len().saturating_sub(1)).any(|at| {
        units[at] == '\\'
            && (units[at + 1] == 'u' && !(hex(at + 2, 4) || units.get(at + 2) == Some(&'{'))
                || units[at + 1] == 'x' && !hex(at + 2, 2))
    })
}
