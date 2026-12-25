//! The JavaScript values knip's argument parser produces, with the JavaScript readings the script rules rely on:
//! truthiness, `String(value)`, strict equality with a string and `Number(text)` for the texts it coerces.

#[derive(Clone, Debug, PartialEq)]
pub enum Js {
    Undefined,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Js>),
    Object(Vec<(String, Js)>),
}

impl Js {
    pub fn truthy(&self) -> bool {
        match self {
            Js::Undefined => false,
            Js::Bool(value) => *value,
            Js::Number(value) => *value != 0.0 && !value.is_nan(),
            Js::Text(text) => !text.is_empty(),
            Js::List(_) | Js::Object(_) => true,
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Js::Text(text) = self { Some(text) } else { None }
    }

    pub fn is(&self, text: &str) -> bool {
        self.text() == Some(text)
    }

    pub fn get(&self, key: &str) -> Js {
        match self {
            Js::Object(fields) => fields
                .iter()
                .find(|(name, _)| name == key)
                .map_or(Js::Undefined, |(_, v)| v.clone()),
            _ => Js::Undefined,
        }
    }

    /// `[value].flat()`.
    pub fn flat(&self) -> Vec<Js> {
        match self {
            Js::List(items) => items.clone(),
            other => vec![other.clone()],
        }
    }

    /// `String(value)`, for the values whose text is plain; `None` for objects and lists of them.
    pub fn string(&self) -> Option<String> {
        match self {
            Js::Undefined => Some("undefined".to_string()),
            Js::Bool(value) => Some(value.to_string()),
            Js::Number(value) => Some(number_text(*value)),
            Js::Text(text) => Some(text.clone()),
            Js::List(items) => {
                let texts: Option<Vec<String>> = items
                    .iter()
                    .map(|item| {
                        if matches!(item, Js::Undefined) {
                            Some(String::new())
                        } else {
                            item.string()
                        }
                    })
                    .collect();
                texts.map(|texts| texts.join(","))
            }
            Js::Object(_) => None,
        }
    }
}

/// knip's `coerce`: hexadecimal and decimal texts become numbers; `None` for a hexadecimal text too long to convert
/// exactly here.
pub fn coerce(text: &str) -> Option<Js> {
    if is_hex(text) {
        let digits = &text[2..];
        if digits.len() > 13 {
            return None;
        }
        let value = digits.chars().fold(0.0_f64, |sum, digit| {
            sum * 16.0 + f64::from(digit.to_digit(16).unwrap_or(0))
        });
        return Some(Js::Number(value));
    }
    if is_decimal(text) {
        return text.parse::<f64>().ok().map(Js::Number);
    }
    Some(Js::Text(text.to_string()))
}

fn is_hex(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.len() > 2 && lower.starts_with("0x") && lower[2..].chars().all(|c| c.is_ascii_hexdigit())
}

fn is_decimal(text: &str) -> bool {
    let body = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) if body.as_bytes()[at] == b'e' => (&body[..at], Some(&body[at + 1..])),
        Some(_) => return false,
        None => (body, None),
    };
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let mantissa_ok = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            (digits(whole) && fraction.chars().all(|c| c.is_ascii_digit())) || (whole.is_empty() && digits(fraction))
        }
        None => digits(mantissa),
    };
    let exponent_ok = exponent.is_none_or(|part| digits(part.strip_prefix(['-', '+']).unwrap_or(part)));
    mantissa_ok && exponent_ok
}

/// `Number.prototype.toString()` for a finite or infinite number.
pub fn number_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let k = digits.len() as i32;
    let n = exponent + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n - 1 < 0 { "-" } else { "+" };
        let rest = if k > 1 {
            format!(".{}", &digits[1..])
        } else {
            String::new()
        };
        format!("{}{rest}e{sign}{}", &digits[..1], (n - 1).abs())
    };
    format!("{sign}{body}")
}

/// `path.posix.join`.
pub fn join(left: &str, right: &str) -> String {
    let joined = [left, right]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    if joined.is_empty() {
        return ".".to_string();
    }
    let absolute = joined.starts_with('/');
    let trailing = joined.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            other => parts.push(other),
        }
    }
    let body = parts.join("/");
    let mut out = match (absolute, body.is_empty()) {
        (true, _) => format!("/{body}"),
        (false, true) => ".".to_string(),
        (false, false) => body,
    };
    if trailing && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// `path.posix.dirname`.
pub fn dirname(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return if path.starts_with('/') { "/" } else { "." }.to_string();
    }
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(at) => {
            let parent = trimmed[..at].trim_end_matches('/');
            if parent.is_empty() {
                "/".to_string()
            } else {
                parent.to_string()
            }
        }
        None => ".".to_string(),
    }
}

/// Names `in` finds on a plain object through its prototype, which the rules must not read as their own keys.
pub fn is_prototype_key(name: &str) -> bool {
    matches!(
        name,
        "constructor"
            | "__proto__"
            | "hasOwnProperty"
            | "isPrototypeOf"
            | "propertyIsEnumerable"
            | "toLocaleString"
            | "toString"
            | "valueOf"
            | "__defineGetter__"
            | "__defineSetter__"
            | "__lookupGetter__"
            | "__lookupSetter__"
    )
}
