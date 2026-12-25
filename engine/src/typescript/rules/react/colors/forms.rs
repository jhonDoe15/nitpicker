//! The color forms of `color-text.mts`: hex colors, function colors and Tailwind arbitrary values, each matched the
//! way the original regular expression matches it.
use super::text::{Text, at, before, exact_word, folded_word, is_digit, is_hex, is_word, skip_spaces, until};

const FUNCTION_NAMES: [&str; 9] = ["rgba", "rgb", "hsla", "hsl", "hwb", "lab", "lch", "oklab", "oklch"];
const COLOR_SPACES: [&str; 8] = [
    "srgb",
    "display-p3",
    "a98-rgb",
    "prophoto-rgb",
    "rec2020",
    "xyz-d50",
    "xyz-d65",
    "xyz",
];

fn is_dash(code: u32) -> bool {
    code == u32::from(b'-')
}

fn is_number_start(code: u32) -> bool {
    is_digit(code) || matches!(char::from_u32(code), Some('.' | '+' | '-'))
}

/// The end of the `)` that closes `[^)\]]*\)` from `index`.
fn closing(text: Text, index: usize) -> Option<usize> {
    let stop = until(text, index, |code| code == u32::from(b')') || code == u32::from(b']'));
    (at(text, stop) == Some(u32::from(b')'))).then_some(stop + 1)
}

/// `FUNCTION_FORMS` at `index` with the `iu` flags: where the color ends.
pub fn function_form(text: Text, index: usize) -> Option<usize> {
    for name in FUNCTION_NAMES {
        let Some(end) = folded_word(text, index, name) else {
            continue;
        };
        if at(text, end) != Some(u32::from(b'(')) {
            continue;
        }
        let first = skip_spaces(text, end + 1);
        if at(text, first).is_some_and(is_number_start) {
            return closing(text, first + 1);
        }
    }
    let open = folded_word(text, index, "color")?;
    if at(text, open) != Some(u32::from(b'(')) {
        return None;
    }
    let first = skip_spaces(text, open + 1);
    COLOR_SPACES.iter().find_map(|space| {
        let end = folded_word(text, first, space)?;
        if at(text, end).is_some_and(|code| is_word(code, true)) {
            return None;
        }
        closing(text, end)
    })
}

/// `(?<![\w-])(FUNCTION_FORMS)`: the first function color in the text.
pub fn function_call(text: Text) -> Option<(usize, usize)> {
    (0..text.len()).find_map(|start| {
        if before(text, start).is_some_and(|code| is_word(code, true) || is_dash(code)) {
            return None;
        }
        function_form(text, start).map(|end| (start, end))
    })
}

/// `#HEX_BODY` at `index`: where the digits end when there are 3, 4, 6 or 8 of them.
fn hex_run(text: Text, index: usize) -> Option<usize> {
    if at(text, index) != Some(u32::from(b'#')) {
        return None;
    }
    let end = until(text, index + 1, |code| !is_hex(code));
    matches!(end - index - 1, 3 | 4 | 6 | 8).then_some(end)
}

fn hex_start_allowed(text: Text, index: usize) -> bool {
    !before(text, index)
        .is_some_and(|code| is_word(code, false) || matches!(char::from_u32(code), Some('&' | '#' | '/' | '-')))
}

/// `(?<![\w&#/-])(#HEX(?![\w-]))`, and with `selector_free` also `(?![^;}]*\{)`: the first hex color in the text.
pub fn hex_color(text: Text, selector_free: bool) -> Option<(usize, usize)> {
    (0..text.len()).find_map(|start| {
        let end = hex_run(text, start).filter(|_| hex_start_allowed(text, start))?;
        if at(text, end).is_some_and(|code| is_word(code, false) || is_dash(code)) {
            return None;
        }
        let in_selector = until(text, end, |code| code == u32::from(b';') || code == u32::from(b'}'));
        let opens = text[end..in_selector].contains(&u32::from(b'{'));
        (!(selector_free && opens)).then_some((start, end))
    })
}

fn is_class_character(code: u32) -> bool {
    is_word(code, true) || matches!(char::from_u32(code), Some(':' | '/' | '-'))
}

/// `(?<!\w)[\w:/-]*-\[(CASELESS_HEX|FUNCTION_FORMS)\]`: the first Tailwind arbitrary color value.
pub fn arbitrary_value(text: Text) -> Option<(usize, usize)> {
    let mut run_end = vec![0; text.len() + 1];
    for index in (0..text.len()).rev() {
        run_end[index] = if is_class_character(text[index]) {
            run_end[index + 1].max(index + 1)
        } else {
            index
        };
    }
    (0..text.len()).find_map(|start| {
        if before(text, start).is_some_and(|code| is_word(code, true)) {
            return None;
        }
        let end = run_end[start];
        if end == start || !is_dash(text[end - 1]) || at(text, end) != Some(u32::from(b'[')) {
            return None;
        }
        let first = end + 1;
        let color_end = if at(text, first) == Some(u32::from(b'#')) {
            let digits = until(text, first + 1, |code| !is_hex(code));
            matches!(digits - first - 1, 3 | 4 | 6 | 8).then_some(digits)
        } else {
            function_form(text, first)
        }?;
        (at(text, color_end) == Some(u32::from(b']'))).then_some((first, color_end))
    })
}

/// `^(?:FUNCTION_FORMS)$`.
pub fn whole_function(text: Text) -> bool {
    function_form(text, 0) == Some(text.len())
}

/// `^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$` and, with `short`, `^#[0-9a-fA-F]{3,4}$`.
pub fn whole_hex(text: Text, short: bool) -> bool {
    let digits = text.len().saturating_sub(1);
    exact_word(text, 0, "#").is_some()
        && text[1..].iter().all(|code| is_hex(*code))
        && (matches!(digits, 6 | 8) || (short && matches!(digits, 3 | 4)))
}
