//! The regular expressions picomatch builds, matched without backtracking: a workspace's files are matched against
//! hundreds of ignore globs, which took most of a knip answer on the JavaScript matcher. Whether an expression without
//! captures matches does not depend on the order JavaScript tries things in, so this follows the set of positions a
//! match may have reached, as the bits of a number, piece by piece. It takes only the pieces picomatch writes, for
//! ASCII paths of one line; anything else stays with the JavaScript matcher.
type Places = u128;
type Choices = Vec<Vec<Piece>>;

#[derive(Debug)]
enum Piece {
    Byte(u8),
    /// `.`, on a path of one line.
    Any,
    /// A class such as `[^/]` or `[jt]`, as the bits of the ASCII characters it takes.
    Of(u128),
    Start,
    End,
    Group(Choices),
    /// `(?=..)`, or `(?!..)` when it is not to match.
    Ahead(Choices, bool),
    /// Fewest and most rounds.
    Repeat(Box<Piece>, u32, u32),
}

pub(super) struct Quick {
    pieces: Vec<Piece>,
    /// Text that every match starts with.
    prefix: String,
    /// Text that every match holds.
    needed: String,
}

impl Quick {
    /// The expression for `source`, `None` when it is not anchored at its start or holds any other piece.
    pub(super) fn new(source: &str) -> Option<Quick> {
        let mut reader = Reader {
            source: source.as_bytes(),
            at: 0,
        };
        let mut choices = reader.choices()?;
        let pieces = choices
            .pop()
            .filter(|pieces| choices.is_empty() && matches!(pieces.first(), Some(Piece::Start)))?;
        if reader.at < source.len() {
            return None;
        }
        let mut needed = String::new();
        longest_text(&pieces, &mut needed);
        let mut prefix = String::new();
        first_text(&pieces, &mut prefix);
        Some(Quick { pieces, prefix, needed })
    }

    /// Whether `path` matches, `None` for a path that JavaScript may read otherwise or that is too long for `Places`.
    pub(super) fn is_match(&self, path: &str) -> Option<bool> {
        if !path.starts_with(&self.prefix) || !path.contains(&self.needed) {
            return Some(false);
        }
        if !path.is_ascii() || path.contains(['\n', '\r']) || path.len() >= Places::BITS as usize {
            return None;
        }
        Some(all(&self.pieces, 1, path.as_bytes()) != 0)
    }
}

/// The plain text that the pieces start with, into the groups of one choice; whether it goes on behind them.
fn first_text(pieces: &[Piece], text: &mut String) -> bool {
    pieces.iter().all(|piece| match piece {
        Piece::Start => true,
        Piece::Byte(byte) => {
            text.push(char::from(*byte));
            true
        }
        Piece::Group(choices) => matches!(choices.as_slice(), [only] if first_text(only, text)),
        _ => false,
    })
}

/// The longest run of plain text in the pieces, and in the groups of one choice among them.
fn longest_text(pieces: &[Piece], longest: &mut String) {
    let mut run = String::new();
    for piece in pieces {
        if let Piece::Byte(byte) = piece {
            run.push(char::from(*byte));
            if run.len() > longest.len() {
                longest.clone_from(&run);
            }
            continue;
        }
        run.clear();
        if let Piece::Group(choices) = piece
            && let [only] = choices.as_slice()
        {
            longest_text(only, longest);
        }
    }
}

/// Where the pieces, one after the other, lead from the places `from`.
fn all(pieces: &[Piece], from: Places, path: &[u8]) -> Places {
    let mut places = from;
    for piece in pieces {
        if places == 0 {
            break;
        }
        places = one(piece, places, path);
    }
    places
}

fn any(choices: &Choices, from: Places, path: &[u8]) -> Places {
    choices.iter().fold(0, |found, pieces| found | all(pieces, from, path))
}

fn one(piece: &Piece, from: Places, path: &[u8]) -> Places {
    match piece {
        Piece::Byte(byte) => after(from, path, |next| next == *byte),
        Piece::Any => after(from, path, |_| true),
        Piece::Of(taken) => after(from, path, |next| taken & (1 << next) != 0),
        Piece::Start => from & 1,
        Piece::End => from & (1 << path.len()),
        Piece::Group(choices) => any(choices, from, path),
        Piece::Ahead(choices, wanted) => kept(from, |place| (any(choices, place, path) != 0) == *wanted),
        Piece::Repeat(piece, fewest, most) => {
            let mut found = if *fewest == 0 { from } else { 0 };
            let mut places = from;
            for round in 1..=*most {
                places = one(piece, places, path);
                if round >= *fewest {
                    places &= !found;
                    found |= places;
                }
                if places == 0 {
                    break;
                }
            }
            found
        }
    }
}

/// The places behind the bytes that fit.
fn after(from: Places, path: &[u8], fits: impl Fn(u8) -> bool) -> Places {
    let within = from & !(1 << path.len());
    kept(within, |place| fits(path[place.trailing_zeros() as usize])) << 1
}

fn kept(from: Places, keeps: impl Fn(Places) -> bool) -> Places {
    let (mut rest, mut found) = (from, 0);
    while rest != 0 {
        let place = rest.isolate_lowest_one();
        rest ^= place;
        if keeps(place) {
            found |= place;
        }
    }
    found
}

struct Reader<'s> {
    source: &'s [u8],
    at: usize,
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
    fn choices(&mut self) -> Option<Choices> {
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
