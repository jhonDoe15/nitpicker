//! javac reads Unicode escapes before tokens, so a comment can open or close with an escaped `/` or `*`
//! (`/* note */`) and a bracket or separator in code can be an escape (`a[0]`). The grammar sees none of
//! that. In the masked text such a comment delimiter becomes the plain one, written at the edge of the delimiter
//! that keeps the comment's span (`/*` first, `*/` last, the rest spaces), and an escaped separator becomes the
//! character itself, where a node that starts at it starts (`(`, `[`, `{`, `,`) or ends at it ends (`)`, `]`,
//! `}`, `;`). Escapes of other tokens (quotes, operators, digits, keywords) are left, so the file stays broken.

struct Unit {
    value: u16,
    start: usize,
    end: usize,
    escaped: bool,
}

/// The file as javac reads it: one unit per character, a Unicode escape (after an even run of backslashes) as the
/// unit it stands for, with the byte span it is written in.
fn units(text: &str) -> Vec<Unit> {
    let raw = text.as_bytes();
    let mut out = Vec::new();
    let mut backslashes = 0usize;
    let mut at = 0;
    while at < raw.len() {
        if raw[at] == b'\\' && backslashes.is_multiple_of(2) && raw.get(at + 1) == Some(&b'u') {
            let mut digits = at + 1;
            while raw.get(digits) == Some(&b'u') {
                digits += 1;
            }
            let value = raw
                .get(digits..digits + 4)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u16::from_str_radix(hex, 16).ok());
            if let Some(value) = value.filter(|_| raw[digits..digits + 4].iter().all(u8::is_ascii_hexdigit)) {
                out.push(Unit {
                    value,
                    start: at,
                    end: digits + 4,
                    escaped: true,
                });
                backslashes = 0;
                at = digits + 4;
                continue;
            }
        }
        backslashes = if raw[at] == b'\\' { backslashes + 1 } else { 0 };
        let width = text[at..].chars().next().map_or(1, char::len_utf8);
        out.push(Unit {
            value: if width == 1 { u16::from(raw[at]) } else { 0xffff },
            start: at,
            end: at + width,
            escaped: false,
        });
        at += width;
    }
    out
}

fn is(unit: Option<&Unit>, ascii: u8) -> bool {
    unit.is_some_and(|unit| unit.value == u16::from(ascii))
}

#[derive(PartialEq)]
enum State {
    Code,
    Line,
    Block,
    Quoted(u8),
    TextBlock,
}

/// The rewrites: the byte span and what it becomes, as many bytes long; and whether an escaped line break ends a
/// `//` comment, which the grammar cannot see (the code after it reads as part of the comment).
fn rewrites(units: &[Unit]) -> (Vec<(usize, usize, Vec<u8>)>, bool) {
    let mut reader = Reader {
        units,
        out: Vec::new(),
        cut: false,
        state: State::Code,
    };
    let mut at = 0;
    while at < units.len() {
        at += match reader.state {
            State::Code => reader.code(at),
            State::Line => reader.line(at),
            State::Block => reader.block(at),
            State::Quoted(quote) => reader.quoted(at, quote),
            State::TextBlock => reader.text_block(at),
        };
    }
    (reader.out, reader.cut)
}

/// Each step reads the unit at a place in one state and gives how many units it took.
struct Reader<'u> {
    units: &'u [Unit],
    out: Vec<(usize, usize, Vec<u8>)>,
    cut: bool,
    state: State,
}

impl Reader<'_> {
    fn is(&self, at: usize, byte: u8) -> bool {
        is(self.units.get(at), byte)
    }

    fn is_line_end(&self, at: usize) -> bool {
        self.is(at, b'\n') || self.is(at, b'\r')
    }

    fn quotes(&self, at: usize) -> bool {
        (at..at + 3).all(|at| self.is(at, b'"'))
    }

    /// Writes a comment delimiter plainly, at the edge of its span, when it holds an escape.
    fn delimiter(&mut self, at: usize, plain: [u8; 2], last: bool) {
        let (first, second) = (&self.units[at], &self.units[at + 1]);
        if !first.escaped && !second.escaped {
            return;
        }
        let length = second.end - first.start;
        let mut bytes = vec![b' '; length];
        let from = if last { length - 2 } else { 0 };
        bytes[from..from + 2].copy_from_slice(&plain);
        self.out.push((first.start, second.end, bytes));
    }

    fn code(&mut self, at: usize) -> usize {
        if self.is(at, b'/') && self.is(at + 1, b'*') {
            self.delimiter(at, *b"/*", false);
            self.state = State::Block;
            return 2;
        }
        if self.is(at, b'/') && self.is(at + 1, b'/') {
            self.delimiter(at, *b"//", false);
            self.state = State::Line;
            return 2;
        }
        if self.quotes(at) {
            self.state = State::TextBlock;
            return 3;
        }
        if self.is(at, b'"') || self.is(at, b'\'') {
            self.state = State::Quoted(self.units[at].value as u8);
        } else if self.units[at].escaped {
            self.separator(at);
        }
        1
    }

    fn separator(&mut self, at: usize) {
        let here = &self.units[at];
        let character = u8::try_from(here.value).ok().filter(|byte| b"([{,)]};".contains(byte));
        let Some(character) = character else { return };
        let mut bytes = vec![b' '; here.end - here.start];
        let place = if b"([{,".contains(&character) {
            0
        } else {
            bytes.len() - 1
        };
        bytes[place] = character;
        self.out.push((here.start, here.end, bytes));
    }

    fn line(&mut self, at: usize) -> usize {
        if self.is_line_end(at) {
            self.cut |= self.units[at].escaped;
            self.state = State::Code;
        }
        1
    }

    fn block(&mut self, at: usize) -> usize {
        if !self.is(at, b'*') || !self.is(at + 1, b'/') {
            return 1;
        }
        self.delimiter(at, *b"*/", true);
        self.state = State::Code;
        2
    }

    fn quoted(&mut self, at: usize, quote: u8) -> usize {
        if self.is(at, b'\\') {
            return 2;
        }
        if self.is(at, quote) || self.is_line_end(at) {
            self.state = State::Code;
        }
        1
    }

    fn text_block(&mut self, at: usize) -> usize {
        if self.is(at, b'\\') {
            return 2;
        }
        if !self.quotes(at) {
            return 1;
        }
        self.state = State::Code;
        3
    }
}

/// Whether a `//` comment of the file ends at an escaped line break (`\u000a`, `\u000d`).
pub(crate) fn cut_line_comment(text: &str) -> bool {
    text.contains("\\u") && rewrites(&units(text)).1
}

pub(super) fn mask_escaped_delimiters(text: &str, bytes: &mut Option<Vec<u8>>) {
    for (start, end, replacement) in rewrites(&units(text)).0 {
        bytes.get_or_insert_with(|| text.as_bytes().to_vec())[start..end].copy_from_slice(&replacement);
    }
}
