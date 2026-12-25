use super::code::Code;
use regex::Regex;
use std::sync::LazyLock;

const WHEN: &str = "when";

/// The grammar reads `when` after the type of a pattern as the start of a guard. Where it names the pattern's
/// variable (`case String when ->`, `o instanceof Box(String when)`) its last letter becomes a `_`, and the rules
/// read the name from the real text.
pub(super) fn mask_variables_named_when(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    static OPENING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:case|instanceof)\b").expect("pattern"));
    let code = code.bytes();
    for opening in OPENING.find_iter(text).filter(|opening| code[opening.start()]) {
        let mut reader = Reader {
            text,
            code,
            at: opening.end(),
            named: Vec::new(),
        };
        reader.pattern();
        for at in reader.named {
            bytes.get_or_insert_with(|| text.as_bytes().to_vec())[at + WHEN.len() - 1] = b'_';
        }
    }
}

struct Reader<'t> {
    text: &'t str,
    code: &'t [bool],
    at: usize,
    named: Vec<usize>,
}

impl<'t> Reader<'t> {
    /// Reads one pattern: a type, then the patterns of a record or the name of a variable. Nothing comes back where
    /// the text is no pattern.
    fn pattern(&mut self) -> Option<()> {
        self.modifiers();
        self.written_type()?;
        if self.take(b'(') {
            while !self.take(b')') {
                self.pattern()?;
                self.take(b',');
            }
            return Some(());
        }
        let start = self.next();
        if self.word()? == WHEN {
            self.named.push(start);
        }
        Some(())
    }

    fn modifiers(&mut self) {
        let next = self.next();
        self.at = crate::java::annotations_run::run_from(self.text, next).1;
        let start = self.next();
        if self.word() == Some("final") {
            return self.modifiers();
        }
        self.at = start;
    }

    fn written_type(&mut self) -> Option<()> {
        self.word()?;
        loop {
            if self.take(b'.') {
                self.modifiers();
                self.word()?;
            } else if self.take(b'<') {
                self.closed(b'<', b'>')?;
            } else if self.take(b'[') {
                self.closed(b'[', b']')?;
            } else {
                return Some(());
            }
        }
    }

    /// Goes past the bracket that closes the one just read.
    fn closed(&mut self, open: u8, close: u8) -> Option<()> {
        let mut depth = 1usize;
        while depth > 0 {
            let at = self.next();
            match *self.text.as_bytes().get(at)? {
                b';' | b'{' | b'}' => return None,
                byte if byte == open => depth += 1,
                byte if byte == close => depth -= 1,
                _ => {}
            }
            self.at = at + 1;
        }
        Some(())
    }

    /// The next byte of code that is not white space.
    fn next(&mut self) -> usize {
        let bytes = self.text.as_bytes();
        while self.at < bytes.len() && (!self.code[self.at] || bytes[self.at].is_ascii_whitespace()) {
            self.at += 1;
        }
        self.at
    }

    fn take(&mut self, wanted: u8) -> bool {
        let at = self.next();
        let found = self.text.as_bytes().get(at) == Some(&wanted);
        self.at += usize::from(found);
        found
    }

    fn word(&mut self) -> Option<&'t str> {
        let start = self.next();
        let text = self.text;
        let rest = &text[start..];
        let length = rest
            .find(|part: char| !(part.is_alphanumeric() || matches!(part, '_' | '$')))
            .unwrap_or(rest.len());
        self.at += length;
        (length > 0).then(|| &rest[..length])
    }
}
