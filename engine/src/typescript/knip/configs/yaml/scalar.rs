//! One-line YAML nodes: plain, single- and double-quoted scalars and flow collections, resolved by the core schema
//! of the `yaml` package, plus the key of a block mapping entry. Forms this reader is not sure of answer `None`.
use serde_json::{Map, Number, Value};

pub enum Entry<'a> {
    Pair(String, &'a str),
    Scalar,
}

/// Whether `text` (a line after its indent) starts a block mapping entry, with its key and what follows the `:`.
pub fn entry(text: &str) -> Option<Entry<'_>> {
    if text.starts_with('"') || text.starts_with('\'') {
        let (key, rest) = quoted(text)?;
        if key.len() > 1000 {
            return None;
        }
        let after = rest.trim_start_matches(' ');
        return Some(match after.strip_prefix(':') {
            Some(value) if value.is_empty() || value.starts_with(' ') => Entry::Pair(key, value),
            _ => Entry::Scalar,
        });
    }
    if text.starts_with('[') || text.starts_with('{') {
        return Some(Entry::Scalar);
    }
    let body = text.find(" #").map_or(text, |at| &text[..at]);
    let colon = body
        .char_indices()
        .find(|&(at, c)| c == ':' && matches!(body[at + 1..].chars().next(), None | Some(' ')));
    let Some((at, _)) = colon else {
        return Some(Entry::Scalar);
    };
    let key = body[..at].trim_end_matches(' ');
    if key.is_empty() || key.len() > 1000 || key.contains('#') || !plain_start(key) {
        return None;
    }
    match resolve(key)? {
        Value::String(key) => Some(Entry::Pair(key, &text[at + 1..])),
        _ => None,
    }
}

/// A quoted scalar that is the whole of `text`, but for a comment after it.
pub fn inline(text: &str) -> Option<Value> {
    let (value, rest) = quoted(text)?;
    inline_end(rest).then_some(Value::String(value))
}

/// Whether `rest`, after a node on its line, holds nothing but a comment.
pub fn inline_end(rest: &str) -> bool {
    rest.is_empty()
        || (rest.starts_with(' ') && matches!(rest.trim_start_matches(' ').chars().next(), None | Some('#')))
}

/// The plain scalar text on one line and whether a comment ends it; `None` where the line is no plain scalar text
/// this reader is sure of.
pub fn plain_body(text: &str, continuation: bool) -> Option<(&str, bool)> {
    let comment = text.find(" #");
    let body = comment.map_or(text, |at| &text[..at]).trim_end_matches(' ');
    let valid = plain_start(body) && !body.contains(": ") && !body.ends_with(':');
    let continues = !continuation || !matches!(body.chars().next(), Some('-' | '?' | ':'));
    (valid && continues).then_some((body, comment.is_some()))
}

fn plain_start(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return false };
    if matches!(first, '-' | '?' | ':') {
        return matches!(chars.next(), Some(next) if next != ' ');
    }
    !matches!(
        first,
        ',' | '[' | ']' | '{' | '}' | '#' | '&' | '*' | '!' | '|' | '>' | '\'' | '"' | '%' | '@' | '`'
    )
}

fn quoted(text: &str) -> Option<(String, &str)> {
    let quote = text.chars().next()?;
    let mut out = String::new();
    let mut chars = text.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        match c {
            '\'' if quote == '\'' => {
                if text[at + 1..].starts_with('\'') {
                    chars.next();
                    out.push('\'');
                } else {
                    return Some((out, &text[at + 1..]));
                }
            }
            '"' if quote == '"' => return Some((out, &text[at + 1..])),
            '\\' if quote == '"' => {
                let (_, escape) = chars.next()?;
                out.push(match escape {
                    '\\' | '"' | '/' => escape,
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    '0' => '\0',
                    'u' => {
                        let hex: String = (0..4).filter_map(|_| chars.next().map(|(_, c)| c)).collect();
                        let unit = u32::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == 4)?;
                        char::from_u32(unit)?
                    }
                    _ => return None,
                });
            }
            _ => out.push(c),
        }
    }
    None
}

pub fn flow(text: &str) -> Option<(Value, &str)> {
    let close = if text.starts_with('[') { ']' } else { '}' };
    let mut rest = skip_space(&text[1..]);
    let mut items = Vec::new();
    let mut entries: Vec<(String, Value)> = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(close) {
            return Some((
                if close == ']' {
                    Value::Array(items)
                } else {
                    js_object(entries)
                },
                after,
            ));
        }
        if close == '}' {
            let quoted_key = rest.starts_with('"') || rest.starts_with('\'');
            let (key, after) = flow_node(rest, true)?;
            let Value::String(key) = key else { return None };
            if key.len() > 1000 {
                return None;
            }
            let after = if quoted_key {
                after.trim_start_matches(' ')
            } else {
                after
            };
            let after = after.strip_prefix(':')?;
            let spaced = after.starts_with([' ', '\n']);
            if (!quoted_key && !spaced)
                || entries.iter().any(|(seen, _)| *seen == key)
                || key == "<<"
                || key == "__proto__"
            {
                return None;
            }
            let (value, after) = flow_node(skip_space(after), false)?;
            entries.push((key, value));
            rest = after;
        } else {
            let (value, after) = flow_node(rest, false)?;
            items.push(value);
            rest = after;
        }
        rest = skip_space(rest);
        if !rest.starts_with(close) {
            rest = skip_space(rest.strip_prefix(',')?);
            if rest.starts_with(',') {
                return None;
            }
        }
    }
}

fn skip_space(text: &str) -> &str {
    text.trim_start_matches([' ', '\n'])
}

fn flow_node(text: &str, key: bool) -> Option<(Value, &str)> {
    match text.chars().next()? {
        '"' | '\'' => quoted(text).map(|(text, rest)| (Value::String(text), rest)),
        '[' | '{' if !key => flow(text),
        _ => {
            let ends = |at: usize, c: char| match c {
                ',' | '[' | ']' | '{' | '}' | '#' | '\n' => true,
                ':' => matches!(
                    text[at + 1..].chars().next(),
                    None | Some(' ' | '\n' | ',' | '[' | ']' | '{' | '}')
                ),
                _ => false,
            };
            let end = text
                .char_indices()
                .find(|&(at, c)| ends(at, c))
                .map_or(text.len(), |(at, _)| at);
            let body = text[..end].trim_end_matches(' ');
            let after = &text[end..];
            if !plain_start(body) || after.starts_with(['#', '[', '{']) || (after.starts_with(':') && !key) {
                return None;
            }
            Some((resolve(body)?, after))
        }
    }
}

/// The core schema's reading of a plain scalar; number forms other than short decimals are refused.
pub fn resolve(text: &str) -> Option<Value> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Some(Value::Null),
        "true" | "True" | "TRUE" => return Some(Value::Bool(true)),
        "false" | "False" | "FALSE" => return Some(Value::Bool(false)),
        _ => {}
    }
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let decimal = digits(unsigned)
        || unsigned.split_once('.').is_some_and(|(whole, fraction)| {
            (whole.is_empty() && digits(fraction)) || (digits(whole) && (fraction.is_empty() || digits(fraction)))
        });
    if decimal {
        let number: f64 = text.parse().ok()?;
        let count = unsigned.chars().filter(char::is_ascii_digit).count();
        if count > 15 || (number == 0.0 && text.starts_with('-')) {
            return None;
        }
        return js_number(number);
    }
    let hex = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_hexdigit());
    let octal = text
        .strip_prefix("0o")
        .is_some_and(|part| !part.is_empty() && part.chars().all(|c| matches!(c, '0'..='7')));
    let special = matches!(unsigned, ".inf" | ".Inf" | ".INF") || matches!(text, ".nan" | ".NaN" | ".NAN");
    let exponent = unsigned.split_once(['e', 'E']).is_some_and(|(mantissa, power)| {
        let power = power.strip_prefix(['-', '+']).unwrap_or(power);
        let mantissa = digits(mantissa)
            || mantissa.split_once('.').is_some_and(|(whole, fraction)| {
                (whole.is_empty() && digits(fraction)) || (digits(whole) && (fraction.is_empty() || digits(fraction)))
            });
        mantissa && digits(power)
    });
    if octal || text.strip_prefix("0x").is_some_and(hex) || special || exponent {
        return None;
    }
    Some(Value::String(text.to_string()))
}

/// A JavaScript object from entries in source order: integer-like keys come first, ascending.
pub fn js_object(entries: Vec<(String, Value)>) -> Value {
    let (mut indexes, names): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(key, _)| array_index(key).is_some());
    indexes.sort_by_key(|(key, _)| array_index(key));
    Value::Object(indexes.into_iter().chain(names).collect::<Map<_, _>>())
}

fn array_index(key: &str) -> Option<u32> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty() && key.chars().all(|c| c.is_ascii_digit()));
    key.parse::<u32>().ok().filter(|&index| canonical && index != u32::MAX)
}

/// A number as JavaScript prints it: whole numbers without a fraction; others only where the shortest form has no
/// exponent and reads the same.
fn js_number(number: f64) -> Option<Value> {
    if number.fract() == 0.0 {
        let safe = number.abs() < 9007199254740992.0 && (number != 0.0 || number.is_sign_positive());
        return safe.then(|| Value::from(number as i64));
    }
    let value = Number::from_f64(number)?;
    let text = value.to_string();
    let digits = text
        .trim_start_matches(['-', '0', '.'])
        .chars()
        .filter(char::is_ascii_digit)
        .count();
    (!text.contains('e') && number.abs() >= 1e-6 && digits <= 15).then_some(Value::Number(value))
}

/// `value` with every object's keys in JavaScript order and its numbers as JavaScript has them; `None` for a number
/// JavaScript would round or print otherwise.
pub fn js_order(value: Value) -> Option<Value> {
    Some(match value {
        Value::Array(items) => Value::Array(items.into_iter().map(js_order).collect::<Option<_>>()?),
        Value::Object(fields) => js_object(
            fields
                .into_iter()
                .map(|(key, value)| Some((key, js_order(value)?)))
                .collect::<Option<_>>()?,
        ),
        Value::Number(number) => js_number(number.as_f64()?)?,
        other => other,
    })
}
