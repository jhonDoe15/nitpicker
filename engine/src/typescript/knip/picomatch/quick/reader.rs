//! Reads the source of an expression into its pieces; `None` for anything picomatch does not write.
use super::{Choices, Piece};

pub(super) struct Reader<'s> {
    pub(super) source: &'s [u8],
    pub(super) at: usize,
}

impl Reader<'_> {
    fn takes(&mut self, text: &str) -> bool {
        let found = self.source[self.at..].starts_with(text.as_bytes());
        if found {
            self.at += text.len();
        }
        found
    }

    /// The choices up to the end of the group or of the source.
    pub(super) fn choices(&mut self) -> Option<Choices> {
        let mut choices = vec![Vec::new()];
        while self.at < self.source.len() && self.source[self.at] != b')' {
            if self.takes("|") {
                choices.push(Vec::new());
                continue;
            }
            let piece = self.piece()?;
            let piece = self.repeated(piece)?;
            choices.last_mut()?.push(piece);
        }
        Some(choices)
    }

    fn group(&mut self) -> Option<Choices> {
        let choices = self.choices()?;
        self.takes(")").then_some(choices)
    }

    fn piece(&mut self) -> Option<Piece> {
        for (text, wanted) in [("(?=", true), ("(?!", false)] {
            if self.takes(text) {
                return Some(Piece::Ahead(self.group()?, wanted));
            }
        }
        if self.takes("(?:") {
            return self.group().map(Piece::Group);
        }
        let byte = self.source[self.at];
        self.at += 1;
        match byte {
            b'(' if self.source.get(self.at) != Some(&b'?') => self.group().map(Piece::Group),
            b'.' => Some(Piece::Any),
            b'^' => Some(Piece::Start),
            b'$' => Some(Piece::End),
            b'\\' => {
                let escaped = *self.source.get(self.at).filter(|next| next.is_ascii_punctuation())?;
                self.at += 1;
                Some(Piece::Byte(escaped))
            }
            b'[' => self.class().map(Piece::Of),
            b'(' | b']' | b'{' | b'}' | b'*' | b'+' | b'?' => None,
            plain if plain.is_ascii() => Some(Piece::Byte(plain)),
            _ => None,
        }
    }

    /// The class whose `[` is read, of plain characters and ranges of letters or digits.
    fn class(&mut self) -> Option<u128> {
        let is_negated = self.takes("^");
        let mut taken = 0;
        while !self.takes("]") {
            let first = self.class_character()?;
            let last = if self.source.get(self.at) == Some(&b'-') {
                self.at += 1;
                self.class_character()?
            } else {
                first
            };
            if first > last || (first != last && !(first.is_ascii_alphanumeric() && last.is_ascii_alphanumeric())) {
                return None;
            }
            for byte in first..=last {
                taken |= 1 << byte;
            }
        }
        (taken != 0).then_some(if is_negated { !taken } else { taken })
    }

    fn class_character(&mut self) -> Option<u8> {
        let is_escaped = self.takes("\\");
        let byte = *self.source.get(self.at)?;
        self.at += 1;
        let is_plain = if is_escaped {
            byte.is_ascii_punctuation()
        } else {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'/')
        };
        is_plain.then_some(byte)
    }

    /// The piece with the quantifier behind it; whether that is lazy changes no answer.
    fn repeated(&mut self, piece: Piece) -> Option<Piece> {
        let quantifiers = [("*", 0, u32::MAX), ("+", 1, u32::MAX), ("?", 0, 1), ("{1,2}", 1, 2)];
        let Some((_, fewest, most)) = quantifiers.into_iter().find(|(text, _, _)| self.takes(text)) else {
            return Some(piece);
        };
        self.takes("?");
        let is_repeatable = !matches!(piece, Piece::Start | Piece::End | Piece::Ahead(..));
        is_repeatable.then(|| Piece::Repeat(Box::new(piece), fewest, most))
    }
}
