//! The string and array methods eslint-utils allows to be called, and the `String` functions, in UTF-16 units.
use super::super::Js;
use super::super::coerce::{number_of, primitive, strictly_equal, string_of};
use super::{STRING_RANGE, unsure};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text_of(units: &[u16]) -> Option<Js> {
    String::from_utf16(units).ok().map(Js::Str).or_else(unsure)
}

/// `ToIntegerOrInfinity`, `undefined` and a missing argument read as zero.
fn integer(value: Option<&Js>) -> Option<f64> {
    let number = match value {
        None | Some(Js::Undefined) => 0.0,
        Some(value) => number_of(value)?,
    };
    Some(if number.is_nan() { 0.0 } else { number.trunc() })
}

/// A relative index as `slice` and `at` read it: from the end when negative, clamped to the length.
fn relative(number: f64, length: usize) -> usize {
    let length_number = length as f64;
    (if number < 0.0 {
        (length_number + number).max(0.0)
    } else {
        number.min(length_number)
    }) as usize
}

fn clamp(number: f64, length: usize) -> usize {
    number.clamp(0.0, length as f64) as usize
}

fn text_argument(value: Option<&Js>) -> Option<Vec<u16>> {
    match value {
        Some(Js::Regex(_)) => unsure(),
        Some(value) => Some(units(&string_of(&primitive(value)?)?)),
        None => Some(units("undefined")),
    }
}

fn find(text: &[u16], search: &[u16], from: usize) -> Option<usize> {
    (from..=text.len().checked_sub(search.len())?).find(|at| text[*at..].starts_with(search))
}

fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x9..=0xd | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

pub(super) fn string_method(text: &str, name: &str, arguments: &[Js]) -> Option<Js> {
    let all = units(text);
    let length = all.len();
    let first = arguments.first();
    let second = arguments.get(1);
    Some(match name {
        "at" | "charAt" | "charCodeAt" | "codePointAt" => {
            let number = integer(first)?;
            let at = if name == "at" && number < 0.0 {
                number + length as f64
            } else {
                number
            };
            let unit = (at >= 0.0 && at < length as f64).then(|| all[at as usize]);
            match (name, unit) {
                ("at" | "codePointAt", None) => Js::Undefined,
                ("charCodeAt", None) => Js::Num(f64::NAN),
                (_, None) => Js::Str(String::new()),
                ("charCodeAt", Some(unit)) => Js::Num(f64::from(unit)),
                ("codePointAt", Some(unit)) => {
                    let next = all
                        .get(at as usize + 1)
                        .copied()
                        .filter(|next| (0xdc00..0xe000).contains(next));
                    match next.filter(|_| (0xd800..0xdc00).contains(&unit)) {
                        Some(next) => Js::Num(f64::from(
                            0x10000 + ((u32::from(unit) - 0xd800) << 10) + u32::from(next) - 0xdc00,
                        )),
                        None => Js::Num(f64::from(unit)),
                    }
                }
                (_, Some(unit)) => text_of(&[unit])?,
            }
        }
        "concat" => {
            let mut joined = text.to_string();
            for argument in arguments {
                joined.push_str(&string_of(&primitive(argument)?)?);
            }
            Js::Str(joined)
        }
        "startsWith" | "endsWith" | "includes" => {
            let search = text_argument(first)?;
            match name {
                "startsWith" => Js::Bool(all[clamp(integer(second)?, length)..].starts_with(&search)),
                "endsWith" => {
                    let end = if matches!(second, None | Some(Js::Undefined)) {
                        length
                    } else {
                        clamp(integer(second)?, length)
                    };
                    Js::Bool(all[..end].ends_with(&search))
                }
                _ => Js::Bool(find(&all, &search, clamp(integer(second)?, length)).is_some()),
            }
        }
        "indexOf" => {
            let search = text_argument(first)?;
            Js::Num(find(&all, &search, clamp(integer(second)?, length)).map_or(-1.0, |at| at as f64))
        }
        "lastIndexOf" => {
            let search = text_argument(first)?;
            let position = match second {
                None | Some(Js::Undefined) => f64::INFINITY,
                Some(value) => {
                    number_of(value).map(|number| if number.is_nan() { f64::INFINITY } else { number.trunc() })?
                }
            };
            let start = clamp(position, length).min(length.saturating_sub(search.len()));
            let found = (search.len() <= length)
                .then(|| (0..=start).rev().find(|at| all[*at..].starts_with(&search)))
                .flatten();
            Js::Num(found.map_or(-1.0, |at| at as f64))
        }
        "padEnd" | "padStart" => {
            let target = integer(first)?.max(0.0);
            let fill = match second {
                None | Some(Js::Undefined) => vec![0x20],
                Some(value) => units(&string_of(&primitive(value)?)?),
            };
            if target <= length as f64 || fill.is_empty() {
                return Some(Js::Str(text.to_string()));
            }
            if target > STRING_RANGE as f64 {
                return unsure();
            }
            let padding: Vec<u16> = fill.iter().copied().cycle().take(target as usize - length).collect();
            let joined = if name == "padEnd" {
                [all, padding].concat()
            } else {
                [padding, all].concat()
            };
            text_of(&joined)?
        }
        "slice" | "substring" | "substr" => {
            let start = integer(first)?;
            let open = matches!(second, None | Some(Js::Undefined));
            let (from, to) = match name {
                "slice" => (
                    relative(start, length),
                    if open {
                        length
                    } else {
                        relative(integer(second)?, length)
                    },
                ),
                "substring" => {
                    let (one, other) = (
                        clamp(start, length),
                        if open { length } else { clamp(integer(second)?, length) },
                    );
                    (one.min(other), one.max(other))
                }
                _ => {
                    let from = relative(start, length);
                    let count = if open { length } else { clamp(integer(second)?, length) };
                    (from, (from + count).min(length))
                }
            };
            text_of(if from < to { &all[from..to] } else { &[] })?
        }
        "toLowerCase" => Js::Str(text.to_lowercase()),
        "toUpperCase" => Js::Str(text.to_uppercase()),
        "toString" => Js::Str(text.to_string()),
        "trim" | "trimEnd" | "trimRight" | "trimStart" | "trimLeft" => {
            let start = if matches!(name, "trimEnd" | "trimRight") {
                0
            } else {
                all.iter().take_while(|unit| is_js_space(**unit)).count()
            };
            let end = if matches!(name, "trimStart" | "trimLeft") {
                length
            } else {
                length - all.iter().rev().take_while(|unit| is_js_space(**unit)).count()
            };
            text_of(if start < end { &all[start..end] } else { &[] })?
        }
        "normalize" | "isPrototypeOf" => return unsure(),
        _ => return None,
    })
}

fn same_value_zero(one: &Js, other: &Js) -> Option<bool> {
    match (one, other) {
        (Js::Num(one), Js::Num(other)) if one.is_nan() && other.is_nan() => Some(true),
        _ => strictly_equal(one, other).or_else(unsure),
    }
}

pub(super) fn array_method(items: &[Js], name: &str, arguments: &[Js]) -> Option<Js> {
    let length = items.len();
    let first = arguments.first();
    let start_index = |value: Option<&Js>| integer(value).map(|number| relative(number, length));
    Some(match name {
        "at" => {
            let number = integer(first)?;
            let at = if number < 0.0 { number + length as f64 } else { number };
            if at >= 0.0 && at < length as f64 {
                items[at as usize].clone()
            } else {
                Js::Undefined
            }
        }
        "concat" => {
            let mut joined = items.to_vec();
            for argument in arguments {
                match argument {
                    Js::Array(inner) => joined.extend(inner.iter().cloned()),
                    other => joined.push(other.clone()),
                }
            }
            Js::Array(joined)
        }
        "includes" => {
            let target = first.cloned().unwrap_or(Js::Undefined);
            let mut found = false;
            for item in &items[start_index(arguments.get(1))?..] {
                found = found || same_value_zero(item, &target)?;
            }
            Js::Bool(found)
        }
        "indexOf" | "lastIndexOf" => {
            let target = first.cloned().unwrap_or(Js::Undefined);
            let positions: Vec<usize> = if name == "indexOf" {
                (start_index(arguments.get(1))?..length).collect()
            } else {
                let last = match arguments.get(1) {
                    None => length as f64 - 1.0,
                    Some(value) => integer(Some(value)).map(|number| {
                        if number < 0.0 {
                            length as f64 + number
                        } else {
                            number.min(length as f64 - 1.0)
                        }
                    })?,
                };
                (0..length).filter(|at| (*at as f64) <= last).rev().collect()
            };
            let mut found = -1.0;
            for at in positions {
                if strictly_equal(&items[at], &target).or_else(unsure)? {
                    found = at as f64;
                    break;
                }
            }
            Js::Num(found)
        }
        "join" | "toString" => {
            let separator = match first.filter(|_| name == "join") {
                None | Some(Js::Undefined) => ",".to_string(),
                Some(value) => string_of(&primitive(value)?)?,
            };
            let parts: Option<Vec<String>> = items
                .iter()
                .map(|item| match item {
                    Js::Undefined | Js::Null => Some(String::new()),
                    other => string_of(other),
                })
                .collect();
            let parts = parts?;
            if separator.len().saturating_mul(parts.len()) > STRING_RANGE {
                return unsure();
            }
            Js::Str(parts.join(&separator))
        }
        "slice" => {
            let from = start_index(first)?;
            let to = match arguments.get(1) {
                None | Some(Js::Undefined) => length,
                Some(value) => integer(Some(value)).map(|number| relative(number, length))?,
            };
            Js::Array(if from < to {
                items[from..to].to_vec()
            } else {
                Vec::new()
            })
        }
        "entries" | "keys" | "values" | "flat" | "isPrototypeOf" => return unsure(),
        _ => return None,
    })
}

pub(super) fn from_char_code(arguments: &[Js]) -> Option<Js> {
    let mut found = Vec::new();
    for argument in arguments {
        let number = number_of(argument)?;
        found.push(if number.is_finite() {
            number.trunc().rem_euclid(65536.0) as u16
        } else {
            0
        });
    }
    text_of(&found)
}

pub(super) fn from_code_point(arguments: &[Js]) -> Option<Js> {
    let mut found = String::new();
    for argument in arguments {
        let number = number_of(argument)?;
        if number.fract() != 0.0 || !(0.0..=1_114_111.0).contains(&number) {
            return unsure();
        }
        found.push(char::from_u32(number as u32).or_else(unsure)?);
    }
    Some(Js::Str(found))
}
