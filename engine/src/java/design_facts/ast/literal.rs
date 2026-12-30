//! The value of a literal as `String.valueOf` writes the value javac gives it.

/// An `int` or `long` literal, negated when a `-` stands before it.
pub(super) fn integer(written: &str, negated: bool) -> String {
    let text: String = written.chars().filter(|c| *c != '_').collect();
    let long = text.ends_with(['l', 'L']);
    let text = text.trim_end_matches(['l', 'L']);
    let (digits, radix) = match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => (&text[2..], 16),
        [b'0', b'b' | b'B', ..] => (&text[2..], 2),
        [b'0', _, ..] => (&text[1..], 8),
        _ => (text, 10),
    };
    let Ok(value) = u64::from_str_radix(digits, radix) else {
        return written.to_string();
    };
    let value = if negated { value.wrapping_neg() } else { value };
    if long {
        (value as i64).to_string()
    } else {
        (value as i32).to_string()
    }
}

pub(super) fn floating(written: &str) -> String {
    let text: String = written.chars().filter(|c| *c != '_').collect();
    let single = text.ends_with(['f', 'F']);
    let text = text.trim_end_matches(['f', 'F', 'd', 'D']);
    let value = if text.starts_with("0x") || text.starts_with("0X") {
        hexadecimal(&text[2..])
    } else {
        text.parse::<f64>().ok()
    };
    match value {
        Some(value) if single => java_form(
            value as f32 == 0.0,
            f64::from(value as f32),
            &format!("{:e}", value as f32),
        ),
        Some(value) => java_form(value == 0.0, value, &format!("{value:e}")),
        None => written.to_string(),
    }
}

fn hexadecimal(text: &str) -> Option<f64> {
    let (mantissa, exponent) = text.split_once(['p', 'P'])?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = u64::from_str_radix(&format!("{whole}{fraction}"), 16).ok()?;
    let shift = exponent.parse::<i32>().ok()? - 4 * i32::try_from(fraction.len()).ok()?;
    Some(digits as f64 * 2f64.powi(shift))
}

/// `Double.toString` and `Float.toString`, from the shortest digits in `{:e}` form.
fn java_form(zero: bool, value: f64, scientific: &str) -> String {
    if zero {
        return "0.0".to_string();
    }
    if value.is_infinite() {
        return "Infinity".to_string();
    }
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits = mantissa.replace('.', "");
    if !(-3..7).contains(&exponent) {
        let rest = if digits.len() > 1 { &digits[1..] } else { "0" };
        return format!("{}.{rest}E{exponent}", &digits[..1]);
    }
    let Ok(point) = usize::try_from(exponent + 1) else {
        return format!("0.{}{digits}", "0".repeat((-exponent - 1) as usize));
    };
    if point == 0 {
        return format!("0.{digits}");
    }
    let padded = format!("{digits:0<point$}");
    let fraction = if padded.len() > point { &padded[point..] } else { "0" };
    format!("{}.{fraction}", &padded[..point])
}

/// The value of a character literal, a string literal or a text block.
pub(super) fn quoted(written: &str) -> String {
    if let Some(block) = written
        .strip_prefix("\"\"\"")
        .and_then(|rest| rest.strip_suffix("\"\"\""))
    {
        return unescape(&stripped(block));
    }
    let inner = written.get(1..written.len().saturating_sub(1)).unwrap_or("");
    unescape(inner)
}

/// `String.stripIndent` on the lines of a text block, the opening delimiter's line dropped.
fn stripped(block: &str) -> String {
    let block = block.replace("\r\n", "\n");
    let lines: Vec<&str> = block.split('\n').skip(1).collect();
    let blank = |line: &str| line.chars().all(char::is_whitespace);
    let indent = |line: &str| line.len() - line.trim_start().len();
    let last = lines.len().saturating_sub(1);
    let margin = lines
        .iter()
        .enumerate()
        .filter(|(at, line)| *at == last || !blank(line))
        .map(|(_, line)| indent(line))
        .min()
        .unwrap_or(0);
    let cut = |line: &&str| line.get(margin..).unwrap_or("").trim_end().to_string();
    lines.iter().map(cut).collect::<Vec<_>>().join("\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('b') => out.push('\u{8}'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('f') => out.push('\u{c}'),
            Some('r') => out.push('\r'),
            Some('s') => out.push(' '),
            Some('\n') => {}
            Some('u') => {
                while chars.next_if_eq(&'u').is_some() {}
                let code: String = chars.by_ref().take(4).collect();
                let value = u32::from_str_radix(&code, 16).ok().and_then(char::from_u32);
                out.push(value.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some(first @ '0'..='7') => {
                let mut value = first.to_digit(8).unwrap_or(0);
                for _ in 0..if first <= '3' { 2 } else { 1 } {
                    let Some(digit) = chars.peek().and_then(|next| next.to_digit(8)) else {
                        break;
                    };
                    value = value * 8 + digit;
                    chars.next();
                }
                out.push(char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}
