//! The regular expressions picomatch builds, matched without backtracking: a workspace's files are matched against
//! hundreds of ignore globs, which took most of a knip answer on the JavaScript matcher. Whether an expression without
//! captures matches does not depend on the order JavaScript tries things in, so this follows the set of positions a
//! match may have reached, as bits (see `places`), piece by piece (see `steps`). It takes only the pieces picomatch
//! writes, for ASCII paths of one line; anything else stays with the JavaScript matcher.
mod places;
mod reader;
mod steps;

use memchr::memmem::Finder;
use places::{Places, Wide};
use reader::Reader;
use steps::Line;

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
    needed: Finder<'static>,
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
        Some(Quick {
            pieces,
            prefix,
            needed: Finder::new(&needed).into_owned(),
        })
    }

    /// Whether `path` matches, `None` for a path that JavaScript may read otherwise or that has more characters than
    /// the widest set of places holds.
    pub(super) fn is_match(&self, path: &str) -> Option<bool> {
        if !path.starts_with(&self.prefix) || self.needed.find(path.as_bytes()).is_none() {
            return Some(false);
        }
        if !path.is_ascii() || path.contains(['\n', '\r']) {
            return None;
        }
        match path.len() {
            length if length < <u128 as Places>::BITS => Some(self.ends::<u128>(path)),
            length if length < <Wide as Places>::BITS => Some(self.ends::<Wide>(path)),
            _ => None,
        }
    }

    fn ends<P: Places>(&self, path: &str) -> bool {
        Line::<P>::new(path.as_bytes()).all(&self.pieces, P::at(0)) != P::NONE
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
