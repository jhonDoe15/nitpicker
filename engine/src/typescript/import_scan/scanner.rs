//! The TypeScript compiler's scanner (6.0) as `preProcessFile` drives it: standard language variant, trivia
//! skipped, no regular expression or JSX rescans. It reads UTF-16 code units, as the compiler does, so token
//! boundaries and cooked values match it.
pub type Kind = u16;

pub const UNKNOWN: Kind = 0;
pub const END_OF_FILE: Kind = 1;
pub const NON_TEXT_FILE_MARKER: Kind = 8;
pub const NUMERIC_LITERAL: Kind = 9;
pub const BIG_INT_LITERAL: Kind = 10;
pub const STRING_LITERAL: Kind = 11;
pub const REGULAR_EXPRESSION: Kind = 14;
pub const NO_SUBSTITUTION_TEMPLATE: Kind = 15;
pub const TEMPLATE_HEAD: Kind = 16;
pub const TEMPLATE_MIDDLE: Kind = 17;
pub const TEMPLATE_TAIL: Kind = 18;
pub const OPEN_BRACE: Kind = 19;
pub const CLOSE_BRACE: Kind = 20;
pub const OPEN_PAREN: Kind = 21;
pub const CLOSE_PAREN: Kind = 22;
pub const OPEN_BRACKET: Kind = 23;
pub const CLOSE_BRACKET: Kind = 24;
pub const DOT: Kind = 25;
pub const COMMA: Kind = 28;
pub const LESS_THAN: Kind = 30;
pub const ASTERISK: Kind = 42;
pub const SLASH: Kind = 44;
pub const EQUALS: Kind = 64;
pub const SLASH_EQUALS: Kind = 69;
pub const IDENTIFIER: Kind = 80;
pub const PRIVATE_IDENTIFIER: Kind = 81;

pub const EOF: i32 = -1;

#[derive(Clone)]
pub struct State {
    pub pos: usize,
    pub token_start: usize,
    pub token: Kind,
    pub value: Vec<u16>,
}

pub struct Scanner<'t> {
    pub text: &'t [u16],
    pub end: usize,
    pub state: State,
}

pub fn is_line_break(ch: i32) -> bool {
    matches!(ch, 10 | 13 | 0x2028 | 0x2029)
}

pub fn is_white_space_single_line(ch: i32) -> bool {
    matches!(
        ch,
        32 | 9 | 11 | 12 | 160 | 133 | 5760 | 8192..=8203 | 8239 | 8287 | 12288 | 65279
    )
}

pub fn is_digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}

pub fn is_octal_digit(ch: i32) -> bool {
    (48..=55).contains(&ch)
}

pub fn is_hex_digit(ch: i32) -> bool {
    is_digit(ch) || (65..=70).contains(&ch) || (97..=102).contains(&ch)
}

pub fn char_size(ch: i32) -> usize {
    match ch {
        EOF => 0,
        0x10000.. => 2,
        _ => 1,
    }
}

impl<'t> Scanner<'t> {
    pub fn new(text: &'t [u16]) -> Scanner<'t> {
        Scanner {
            text,
            end: text.len(),
            state: State {
                pos: 0,
                token_start: 0,
                token: UNKNOWN,
                value: Vec::new(),
            },
        }
    }

    pub fn at(&self, pos: usize) -> i32 {
        if pos < self.end { i32::from(self.text[pos]) } else { EOF }
    }

    pub fn here(&self) -> i32 {
        self.at(self.state.pos)
    }

    /// `String.prototype.codePointAt`: a surrogate pair read as one code point.
    pub fn code_point(&self, pos: usize) -> i32 {
        let first = self.at(pos);
        let second = self.at(pos + 1);
        if (0xD800..=0xDBFF).contains(&first) && (0xDC00..=0xDFFF).contains(&second) {
            (first - 0xD800) * 0x400 + (second - 0xDC00) + 0x10000
        } else {
            first
        }
    }

    pub fn slice(&self, start: usize, end: usize) -> &'t [u16] {
        &self.text[start.min(self.end)..end.min(self.end)]
    }

    fn punctuation(&mut self, width: usize, kind: Kind) -> Kind {
        self.state.pos += width;
        kind
    }

    /// One of `=`, `==`, `===`: the next characters that continue the operator.
    fn with_equals(&mut self, one: Kind, two: Kind, three: Kind) -> Kind {
        let pos = self.state.pos;
        match (self.at(pos + 1) == 61, self.at(pos + 2) == 61) {
            (true, true) => self.punctuation(3, three),
            (true, false) => self.punctuation(2, two),
            _ => self.punctuation(1, one),
        }
    }

    /// `&&`, `&&=`, `&=`, `&` and the same for `|` and `?` style pairs.
    fn doubled(&mut self, ch: i32, kinds: [Kind; 4]) -> Kind {
        let pos = self.state.pos;
        if self.at(pos + 1) == ch {
            return if self.at(pos + 2) == 61 {
                self.punctuation(3, kinds[0])
            } else {
                self.punctuation(2, kinds[1])
            };
        }
        if self.at(pos + 1) == 61 {
            self.punctuation(2, kinds[2])
        } else {
            self.punctuation(1, kinds[3])
        }
    }

    pub fn scan(&mut self) -> Kind {
        let token = self.scan_token();
        self.state.token = token;
        token
    }

    fn scan_token(&mut self) -> Kind {
        loop {
            let pos = self.state.pos;
            self.state.token_start = pos;
            if pos >= self.end {
                return END_OF_FILE;
            }
            let ch = self.code_point(pos);
            if pos == 0 && ch == 35 && self.at(1) == 33 {
                self.state.pos = (2..self.end).find(|&at| is_line_break(self.at(at))).unwrap_or(self.end);
                continue;
            }
            if let Some(kind) = self.scan_at(ch) {
                return kind;
            }
        }
    }

    /// The token that starts with `ch`, or `None` for trivia, which the caller skips.
    fn scan_at(&mut self, ch: i32) -> Option<Kind> {
        let pos = self.state.pos;
        let next = self.at(pos + 1);
        let kind = match ch {
            10 | 13 | 9 | 11 | 12 | 32 | 160 | 5760 | 8192..=8203 | 8239 | 8287 | 12288 | 65279 => {
                self.state.pos += 1;
                return None;
            }
            33 => self.with_equals(54, 36, 38),
            34 | 39 => {
                self.state.value = self.scan_string();
                STRING_LITERAL
            }
            96 => self.scan_template(false),
            37 => {
                if next == 61 {
                    self.punctuation(2, 70)
                } else {
                    self.punctuation(1, 45)
                }
            }
            38 => self.doubled(38, [77, 56, 74, 51]),
            40 => self.punctuation(1, OPEN_PAREN),
            41 => self.punctuation(1, 22),
            42 => match (next, self.at(pos + 2)) {
                (61, _) => self.punctuation(2, 67),
                (42, 61) => self.punctuation(3, 68),
                (42, _) => self.punctuation(2, 43),
                _ => self.punctuation(1, ASTERISK),
            },
            43 => match next {
                43 => self.punctuation(2, 46),
                61 => self.punctuation(2, 65),
                _ => self.punctuation(1, 40),
            },
            44 => self.punctuation(1, COMMA),
            45 => match next {
                45 => self.punctuation(2, 47),
                61 => self.punctuation(2, 66),
                _ => self.punctuation(1, 41),
            },
            46 if is_digit(next) => {
                self.scan_number();
                NUMERIC_LITERAL
            }
            46 if next == 46 && self.at(pos + 2) == 46 => self.punctuation(3, 26),
            46 => self.punctuation(1, DOT),
            47 => return self.scan_slash(),
            48..=57 => self.scan_numeric(),
            58 => self.punctuation(1, 59),
            59 => self.punctuation(1, 27),
            60 | 61 | 62 | 124 if self.is_conflict_marker(pos) => {
                self.skip_conflict_marker();
                return None;
            }
            60 => self.doubled(60, [71, 48, 33, 30]),
            61 => match (next, self.at(pos + 2)) {
                (61, 61) => self.punctuation(3, 37),
                (61, _) => self.punctuation(2, 35),
                (62, _) => self.punctuation(2, 39),
                _ => self.punctuation(1, EQUALS),
            },
            62 => self.punctuation(1, 32),
            63 if next == 46 && !is_digit(self.at(pos + 2)) => self.punctuation(2, 29),
            63 => match (next, self.at(pos + 2)) {
                (63, 61) => self.punctuation(3, 78),
                (63, _) => self.punctuation(2, 61),
                _ => self.punctuation(1, 58),
            },
            91 => self.punctuation(1, OPEN_BRACKET),
            93 => self.punctuation(1, CLOSE_BRACKET),
            94 => {
                if next == 61 {
                    self.punctuation(2, 79)
                } else {
                    self.punctuation(1, 53)
                }
            }
            123 => self.punctuation(1, OPEN_BRACE),
            124 => self.doubled(124, [76, 57, 75, 52]),
            125 => self.punctuation(1, CLOSE_BRACE),
            126 => self.punctuation(1, 55),
            64 => self.punctuation(1, 60),
            92 => self.scan_backslash(),
            35 => self.scan_hash(),
            65533 => {
                self.state.pos = self.end;
                NON_TEXT_FILE_MARKER
            }
            _ => return self.scan_other(ch),
        };
        Some(kind)
    }

    fn scan_slash(&mut self) -> Option<Kind> {
        let pos = self.state.pos;
        match self.at(pos + 1) {
            47 => {
                self.state.pos = (pos + 2..self.end)
                    .find(|&at| is_line_break(self.at(at)))
                    .unwrap_or(self.end);
                None
            }
            42 => {
                let mut at = pos + 2;
                while at < self.end && !(self.at(at) == 42 && self.at(at + 1) == 47) {
                    at += 1;
                }
                self.state.pos = if at < self.end { at + 2 } else { self.end };
                None
            }
            61 => Some(self.punctuation(2, SLASH_EQUALS)),
            _ => Some(self.punctuation(1, SLASH)),
        }
    }

    fn scan_other(&mut self, ch: i32) -> Option<Kind> {
        if let Some(kind) = self.scan_identifier(ch) {
            return Some(kind);
        }
        self.state.pos += char_size(ch);
        if is_white_space_single_line(ch) || is_line_break(ch) {
            None
        } else {
            Some(UNKNOWN)
        }
    }

    fn is_conflict_marker(&self, pos: usize) -> bool {
        const LENGTH: usize = 7;
        if pos != 0 && !is_line_break(self.at(pos - 1)) {
            return false;
        }
        let ch = self.at(pos);
        pos + LENGTH < self.end
            && (0..LENGTH).all(|offset| self.at(pos + offset) == ch)
            && (ch == 61 || self.at(pos + LENGTH) == 32)
    }

    fn skip_conflict_marker(&mut self) {
        let ch = self.here();
        let mut pos = self.state.pos;
        if ch == 60 || ch == 62 {
            while pos < self.end && !is_line_break(self.at(pos)) {
                pos += 1;
            }
        } else {
            while pos < self.end {
                let current = self.at(pos);
                if (current == 61 || current == 62) && current != ch && self.is_conflict_marker(pos) {
                    break;
                }
                pos += 1;
            }
        }
        self.state.pos = pos;
    }

    /// `lookAhead(() => scan())`: the next token, with the scanner left where it was.
    pub fn peek(&mut self) -> Kind {
        let saved = self.state.clone();
        let token = self.scan();
        self.state = saved;
        token
    }

    /// `reScanSlashToken()` at a `/` that starts a regular expression. One that does not end on its line stays a `/`.
    pub fn rescan_slash(&mut self) -> Kind {
        let mut pos = self.state.token_start + 1;
        let mut in_class = false;
        while pos < self.end && !is_line_break(self.at(pos)) {
            match self.at(pos) {
                92 => pos += 1,
                91 => in_class = true,
                93 => in_class = false,
                47 if !in_class => {
                    let is_after = |at: &usize| !super::identifiers::is_identifier_part(self.at(*at));
                    self.state.pos = (pos + 1..self.end).find(is_after).unwrap_or(self.end);
                    self.state.token = REGULAR_EXPRESSION;
                    break;
                }
                _ => {}
            }
            pos += 1;
        }
        self.state.token
    }

    /// `reScanTemplateToken(false)` at a `}`.
    pub fn rescan_template(&mut self) -> Kind {
        self.state.pos = self.state.token_start;
        let token = self.scan_template(true);
        self.state.token = token;
        token
    }
}
