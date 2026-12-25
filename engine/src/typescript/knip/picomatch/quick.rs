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
    Except(&'static [u8]),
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
        Some(Quick { pieces, needed })
    }

    /// Whether `path` matches, `None` for a path that JavaScript may read otherwise or that is too long for `Places`.
    pub(super) fn is_match(&self, path: &str) -> Option<bool> {
        if !path.is_ascii() || path.contains(['\n', '\r']) || path.len() >= Places::BITS as usize {
            return None;
        }
        Some(path.contains(&self.needed) && all(&self.pieces, 1, path.as_bytes()) != 0)
    }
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
        Piece::Except(bytes) => after(from, path, |next| !bytes.contains(&next)),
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
        let place = rest & rest.wrapping_neg();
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
        for (text, bytes) in [("[^/]", &b"/"[..]), ("[^\\/]", b"/"), ("[^.\\/]", b"./")] {
            if self.takes(text) {
                return Some(Piece::Except(bytes));
            }
        }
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
            b'(' | b'[' | b']' | b'{' | b'}' | b'*' | b'+' | b'?' => None,
            plain if plain.is_ascii() => Some(Piece::Byte(plain)),
            _ => None,
        }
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
