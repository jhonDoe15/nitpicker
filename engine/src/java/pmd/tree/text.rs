//! Java text as its lexer reads it and as Java prints it.

/// Source text with its `\uXXXX` escapes replaced, as the Java lexer sees it.
pub fn unicode_unescaped(written: &str) -> String {
    if !written.contains("\\u") {
        return written.to_string();
    }
    let units: Vec<u16> = written.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let (mut at, mut slashes) = (0, 0);
    while at < units.len() {
        let unit = units[at];
        if unit == u16::from(b'\\') && slashes % 2 == 0 && units.get(at + 1) == Some(&u16::from(b'u')) {
            let mut digits = at + 1;
            while units.get(digits) == Some(&u16::from(b'u')) {
                digits += 1;
            }
            let hex: Option<String> = units.get(digits..digits + 4).map(String::from_utf16_lossy);
            if let Some(value) = hex.and_then(|hex| u16::from_str_radix(&hex, 16).ok()) {
                out.push(value);
                at = digits + 4;
                slashes = 0;
                continue;
            }
        }
        slashes = if unit == u16::from(b'\\') { slashes + 1 } else { 0 };
        out.push(unit);
        at += 1;
    }
    String::from_utf16_lossy(&out)
}

/// A double as Java prints it.
pub fn java_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let size = value.abs();
    if size == 0.0 || (1e-3..1e7).contains(&size) {
        return format!("{value:?}");
    }
    let written = format!("{value:e}");
    let (digits, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let digits = if digits.contains('.') {
        digits.to_string()
    } else {
        format!("{digits}.0")
    };
    format!("{digits}E{exponent}")
}
