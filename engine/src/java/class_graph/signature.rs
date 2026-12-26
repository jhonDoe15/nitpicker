//! The class names in a generic signature (JVMS 4.7.9.1), as `jdeps` reads them.
use super::reader::Found;

struct Signature<'a> {
    text: &'a [u8],
    at: usize,
    bounds: bool,
}

impl Signature<'_> {
    fn peek(&self) -> u8 {
        self.text.get(self.at).copied().unwrap_or(0)
    }

    fn identifier(&mut self) -> String {
        let start = self.at.min(self.text.len());
        while !matches!(self.peek(), 0 | b':' | b';' | b'<' | b'.' | b'>' | b'/') {
            self.at += 1;
        }
        let end = self.at.min(self.text.len());
        String::from_utf8_lossy(&self.text[start..end]).into_owned()
    }

    fn parameters(&mut self, found: &mut Found) {
        if self.peek() != b'<' {
            return;
        }
        self.at += 1;
        while !matches!(self.peek(), 0 | b'>') {
            let before = self.at;
            self.identifier();
            while self.peek() == b':' {
                self.at += 1;
                self.bound(found);
            }
            if self.at == before {
                self.at = self.text.len();
            }
        }
        self.at += 1;
    }

    fn bound(&mut self, found: &mut Found) {
        if matches!(self.peek(), b':' | 0) {
            return;
        }
        let mut ignored = Found::default();
        self.kind(if self.bounds { found } else { &mut ignored });
    }

    fn arguments(&mut self, found: &mut Found) {
        self.at += 1;
        while !matches!(self.peek(), 0 | b'>') {
            match self.peek() {
                b'*' => self.at += 1,
                b'+' | b'-' => {
                    self.at += 1;
                    self.kind(found);
                }
                _ => self.kind(found),
            }
        }
        self.at += 1;
    }

    fn kind(&mut self, found: &mut Found) {
        match self.peek() {
            b'L' => {
                self.at += 1;
                let mut name = String::new();
                loop {
                    name.push_str(&self.identifier());
                    match self.peek() {
                        b'/' => {
                            name.push('/');
                            self.at += 1;
                        }
                        b'<' => self.arguments(found),
                        b'.' => {
                            name.push('$');
                            self.at += 1;
                        }
                        _ => break,
                    }
                }
                self.at += 1;
                found.class(&name);
            }
            b'T' => {
                self.at += 1;
                self.identifier();
                self.at += 1;
            }
            b'[' => {
                self.at += 1;
                self.kind(found);
            }
            _ => self.at += 1,
        }
    }

    fn all(&mut self, found: &mut Found) {
        self.parameters(found);
        while self.at < self.text.len() {
            match self.peek() {
                b'(' | b')' | b'^' => self.at += 1,
                _ => self.kind(found),
            }
        }
    }
}

pub fn names(found: &mut Found, text: &str, bounds: bool) {
    Signature {
        text: text.as_bytes(),
        at: 0,
        bounds,
    }
    .all(found);
}
