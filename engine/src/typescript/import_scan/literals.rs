//! String, template and numeric literals of the compiler's scanner: where each ends and, for strings and templates,
//! the cooked value.
use super::scanner::{
    BIG_INT_LITERAL, Kind, NO_SUBSTITUTION_TEMPLATE, NUMERIC_LITERAL, Scanner, TEMPLATE_HEAD, TEMPLATE_MIDDLE,
    TEMPLATE_TAIL, is_digit, is_hex_digit, is_octal_digit,
};

const BACKSLASH: i32 = 92;

fn unit(ch: i32) -> u16 {
    u16::try_from(ch & 0xFFFF).unwrap_or_default()
}

/// `utf16EncodeAsString`.
pub fn encoded(code: u32) -> Vec<u16> {
    char::from_u32(code).map_or_else(
        || vec![unit(i32::try_from(code).unwrap_or_default())],
        |ch| {
            let mut buffer = [0; 2];
            ch.encode_utf16(&mut buffer).to_vec()
        },
    )
}

impl Scanner<'_> {
    pub fn scan_string(&mut self) -> Vec<u16> {
        let quote = self.here();
        self.state.pos += 1;
        let mut result = Vec::new();
        let mut start = self.state.pos;
        loop {
            let pos = self.state.pos;
            if pos >= self.end {
                result.extend_from_slice(self.slice(start, pos));
                break;
            }
            let ch = self.at(pos);
            if ch == quote {
                result.extend_from_slice(self.slice(start, pos));
                self.state.pos += 1;
                break;
            }
            if ch == BACKSLASH {
                result.extend_from_slice(self.slice(start, pos));
                let escaped = self.scan_escape(true);
                result.extend(escaped);
                start = self.state.pos;
                continue;
            }
            if ch == 10 || ch == 13 {
                result.extend_from_slice(self.slice(start, pos));
                break;
            }
            self.state.pos += 1;
        }
        result
    }

    /// `scanTemplateAndSetTokenValue`: from a backtick or the `}` that closes a substitution.
    pub fn scan_template(&mut self, report: bool) -> Kind {
        let backtick = self.here() == 96;
        self.state.pos += 1;
        let mut start = self.state.pos;
        let mut contents = Vec::new();
        let token = loop {
            let pos = self.state.pos;
            if pos >= self.end {
                contents.extend_from_slice(self.slice(start, pos));
                break if backtick {
                    NO_SUBSTITUTION_TEMPLATE
                } else {
                    TEMPLATE_TAIL
                };
            }
            let ch = self.at(pos);
            if ch == 96 {
                contents.extend_from_slice(self.slice(start, pos));
                self.state.pos += 1;
                break if backtick {
                    NO_SUBSTITUTION_TEMPLATE
                } else {
                    TEMPLATE_TAIL
                };
            }
            if ch == 36 && pos + 1 < self.end && self.at(pos + 1) == 123 {
                contents.extend_from_slice(self.slice(start, pos));
                self.state.pos += 2;
                break if backtick { TEMPLATE_HEAD } else { TEMPLATE_MIDDLE };
            }
            if ch == BACKSLASH {
                contents.extend_from_slice(self.slice(start, pos));
                let escaped = self.scan_escape(report);
                contents.extend(escaped);
                start = self.state.pos;
                continue;
            }
            if ch == 13 {
                contents.extend_from_slice(self.slice(start, pos));
                self.state.pos += 1;
                if self.state.pos < self.end && self.here() == 10 {
                    self.state.pos += 1;
                }
                contents.push(10);
                start = self.state.pos;
                continue;
            }
            self.state.pos += 1;
        };
        self.state.value = contents;
        token
    }

    /// `scanEscapeSequence` of a string or template; `report` is the compiler's `ReportErrors` flag, which decides
    /// whether an invalid escape cooks to a character or stays as written.
    fn scan_escape(&mut self, report: bool) -> Vec<u16> {
        let start = self.state.pos;
        self.state.pos += 1;
        if self.state.pos >= self.end {
            return Vec::new();
        }
        let ch = self.here();
        self.state.pos += 1;
        match ch {
            48..=55 => self.octal_escape(start, ch, report),
            56 | 57 => {
                if report {
                    vec![unit(ch)]
                } else {
                    self.slice(start, self.state.pos).to_vec()
                }
            }
            98 => vec![8],
            116 => vec![9],
            110 => vec![10],
            118 => vec![11],
            102 => vec![12],
            114 => vec![13],
            39 => vec![39],
            34 => vec![34],
            117 if self.state.pos < self.end && self.here() == 123 => {
                self.state.pos -= 2;
                self.scan_extended_unicode_escape()
            }
            117 => self.hex_escape(start, 6),
            120 => self.hex_escape(start, 4),
            13 => {
                if self.state.pos < self.end && self.here() == 10 {
                    self.state.pos += 1;
                }
                Vec::new()
            }
            10 | 0x2028 | 0x2029 => Vec::new(),
            _ => vec![unit(ch)],
        }
    }

    fn octal_escape(&mut self, start: usize, ch: i32, report: bool) -> Vec<u16> {
        let zero_alone = ch == 48 && (self.state.pos >= self.end || !is_digit(self.here()));
        if zero_alone {
            return vec![0];
        }
        let steps = if ch <= 51 { 2 } else { 1 };
        for _ in 0..steps {
            if self.state.pos < self.end && is_octal_digit(self.here()) {
                self.state.pos += 1;
            }
        }
        let written = self.slice(start + 1, self.state.pos);
        if report {
            let code = written
                .iter()
                .fold(0u32, |value, digit| value * 8 + u32::from(*digit - 48));
            return vec![u16::try_from(code).unwrap_or_default()];
        }
        self.slice(start, self.state.pos).to_vec()
    }

    /// `\uXXXX` (`width` 6) or `\xXX` (`width` 4): the escape as written when a digit is missing.
    fn hex_escape(&mut self, start: usize, width: usize) -> Vec<u16> {
        while self.state.pos < start + width {
            if !(self.state.pos < self.end && is_hex_digit(self.here())) {
                return self.slice(start, self.state.pos).to_vec();
            }
            self.state.pos += 1;
        }
        let digits = String::from_utf16_lossy(self.slice(start + 2, self.state.pos));
        vec![u16::from_str_radix(&digits, 16).unwrap_or_default()]
    }

    /// `scanMinimumNumberOfHexDigits(1, false)` as a value, `None` when there is no digit.
    fn hex_value(&mut self) -> Option<u64> {
        let mut value: Option<u64> = None;
        while is_hex_digit(self.here()) {
            let digit = char::from_u32(u32::try_from(self.here()).unwrap_or_default()).and_then(|c| c.to_digit(16));
            value = Some(
                value
                    .unwrap_or(0)
                    .saturating_mul(16)
                    .saturating_add(u64::from(digit.unwrap_or_default())),
            );
            self.state.pos += 1;
        }
        value
    }

    /// `scanExtendedUnicodeEscape` from the backslash of `\u{...}`.
    pub fn scan_extended_unicode_escape(&mut self) -> Vec<u16> {
        let start = self.state.pos;
        self.state.pos += 3;
        let value = self.hex_value();
        let mut invalid = value.is_none_or(|code| code > 0x10_FFFF);
        if self.state.pos >= self.end {
            invalid = true;
        } else if self.here() == 125 {
            self.state.pos += 1;
        } else {
            invalid = true;
        }
        match value {
            Some(code) if !invalid => encoded(u32::try_from(code).unwrap_or_default()),
            _ => self.slice(start, self.state.pos).to_vec(),
        }
    }

    /// `peekExtendedUnicodeEscape`: the value of a `\u{...}` at the scanner's position, or -1.
    pub fn peek_extended_unicode_escape(&mut self) -> i64 {
        let pos = self.state.pos;
        if self.code_point(pos + 1) != 117 || self.code_point(pos + 2) != 123 {
            return -1;
        }
        self.state.pos += 3;
        let value = self.hex_value();
        self.state.pos = pos;
        value.map_or(-1, |code| i64::try_from(code).unwrap_or(i64::MAX))
    }

    /// `peekUnicodeEscape`: the value of a `\uXXXX` at the scanner's position, or -1.
    pub fn peek_unicode_escape(&self) -> i32 {
        let pos = self.state.pos;
        if !(pos + 5 < self.end && self.at(pos + 1) == 117) {
            return -1;
        }
        let digits = self.slice(pos + 2, pos + 6);
        if digits.iter().all(|&digit| is_hex_digit(i32::from(digit))) {
            i32::from_str_radix(&String::from_utf16_lossy(digits), 16).unwrap_or(-1)
        } else {
            -1
        }
    }

    /// Digits and `_` separators, as `scanNumberFragment` consumes them.
    fn skip_fragment(&mut self) {
        while self.here() == 95 || is_digit(self.here()) {
            self.state.pos += 1;
        }
    }

    fn skip_radix_digits(&mut self, base: i32) {
        loop {
            let ch = self.here();
            if ch != 95 && !(is_digit(ch) && ch - 48 < base) {
                break;
            }
            self.state.pos += 1;
        }
    }

    fn big_int_suffix(&mut self) -> Kind {
        if self.here() == 110 {
            self.state.pos += 1;
            return BIG_INT_LITERAL;
        }
        NUMERIC_LITERAL
    }

    /// A token that starts with a digit: `0x`, `0b` and `0o` literals, else `scanNumber`.
    pub fn scan_numeric(&mut self) -> Kind {
        let pos = self.state.pos;
        let prefix = if self.here() == 48 && pos + 2 < self.end {
            self.at(pos + 1) | 0x20
        } else {
            0
        };
        match prefix {
            120 => {
                self.state.pos += 2;
                while self.here() == 95 || is_hex_digit(self.here()) {
                    self.state.pos += 1;
                }
                self.big_int_suffix()
            }
            98 | 111 => {
                self.state.pos += 2;
                self.skip_radix_digits(if prefix == 98 { 2 } else { 8 });
                self.big_int_suffix()
            }
            _ => self.scan_number(),
        }
    }

    /// `scanNumber`, positions only.
    pub fn scan_number(&mut self) -> Kind {
        let mut leading_zero = false;
        if self.here() == 48 {
            self.state.pos += 1;
            if self.here() == 95 {
                self.state.pos -= 1;
                self.skip_fragment();
            } else {
                let digits = self.state.pos;
                while is_digit(self.here()) {
                    self.state.pos += 1;
                }
                let written = self.slice(digits, self.state.pos);
                let octal = written.iter().all(|&digit| is_octal_digit(i32::from(digit)));
                if !octal {
                    leading_zero = true;
                } else if !written.is_empty() {
                    return NUMERIC_LITERAL;
                }
            }
        } else {
            self.skip_fragment();
        }
        let decimal = self.here() == 46;
        if decimal {
            self.state.pos += 1;
            self.skip_fragment();
        }
        let scientific = self.here() == 69 || self.here() == 101;
        if scientific {
            self.state.pos += 1;
            if self.here() == 43 || self.here() == 45 {
                self.state.pos += 1;
            }
            self.skip_fragment();
        }
        if leading_zero {
            return NUMERIC_LITERAL;
        }
        if decimal || scientific {
            self.identifier_after_number();
            return NUMERIC_LITERAL;
        }
        let kind = self.big_int_suffix();
        self.identifier_after_number();
        kind
    }
}
