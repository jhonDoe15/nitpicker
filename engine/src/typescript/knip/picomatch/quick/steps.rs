//! Where the pieces of an expression lead from a set of places in a path. A whole set moves at once: a character class
//! is the set of the places it fits, a repeated one is an addition whose carries run through the places it fits, and
//! a lookahead is the set of the places it holds at, found by following its pieces backwards.
use super::{Choices, Piece, Places};

/// Every character but the slash, which most classes picomatch writes come down to.
const NO_SLASH: u128 = !(1 << b'/');

/// One path, with the places of the characters that nearly every expression asks for.
pub(super) struct Line<'p> {
    path: &'p [u8],
    slashes: Places,
    dots: Places,
    /// Every place with a character behind it.
    inside: Places,
}

impl Line<'_> {
    /// For an ASCII path with fewer characters than `Places` has bits.
    pub(super) fn new(path: &[u8]) -> Line<'_> {
        let places = |wanted: u8| {
            let bits = path.iter().enumerate();
            bits.fold(0, |found, (at, byte)| found | (Places::from(*byte == wanted) << at))
        };
        Line {
            path,
            slashes: places(b'/'),
            dots: places(b'.'),
            inside: (1 << path.len()) - 1,
        }
    }

    /// Where the pieces, one after the other, lead from the places `from`.
    pub(super) fn all(&self, pieces: &[Piece], from: Places) -> Places {
        let mut places = from;
        for piece in pieces {
            if places == 0 {
                break;
            }
            places = self.one(piece, places);
        }
        places
    }

    fn one(&self, piece: &Piece, from: Places) -> Places {
        match piece {
            Piece::Byte(_) | Piece::Any | Piece::Of(_) => self.fitting(piece, from) << 1,
            Piece::Start => from & 1,
            Piece::End => from & self.end(),
            Piece::Group(choices) => choices.iter().fold(0, |found, pieces| found | self.all(pieces, from)),
            Piece::Ahead(choices, wanted) => from & self.holding(choices, *wanted),
            Piece::Repeat(piece, fewest, u32::MAX) if let Some(taken) = self.step(piece) => {
                let first = if *fewest == 0 { from } else { (from & taken) << 1 };
                run_through(first, taken)
            }
            Piece::Repeat(piece, fewest, most) => rounds(from, (*fewest, *most), |places| self.one(piece, places)),
        }
    }

    /// The places from which the pieces, one after the other, lead to one of the places `to`.
    fn all_back(&self, pieces: &[Piece], to: Places) -> Places {
        pieces
            .iter()
            .rev()
            .fold(to, |places, piece| self.one_back(piece, places))
    }

    fn one_back(&self, piece: &Piece, to: Places) -> Places {
        match piece {
            Piece::Byte(_) | Piece::Any | Piece::Of(_) => self.fitting(piece, to >> 1),
            Piece::Start => to & 1,
            Piece::End => to & self.end(),
            Piece::Group(choices) => self.any_back(choices, to),
            Piece::Ahead(choices, wanted) => to & self.holding(choices, *wanted),
            Piece::Repeat(piece, fewest, u32::MAX) if let Some(taken) = self.step(piece) => {
                let first = if *fewest == 0 { to } else { (to >> 1) & taken };
                run_through(first.reverse_bits(), (taken << 1).reverse_bits()).reverse_bits()
            }
            Piece::Repeat(piece, fewest, most) => rounds(to, (*fewest, *most), |places| self.one_back(piece, places)),
        }
    }

    fn any_back(&self, choices: &Choices, to: Places) -> Places {
        choices
            .iter()
            .fold(0, |found, pieces| found | self.all_back(pieces, to))
    }

    /// The places at which a lookahead for the choices, or for none of them, holds.
    fn holding(&self, choices: &Choices, wanted: bool) -> Places {
        let everywhere = self.inside | self.end();
        let found = self.any_back(choices, everywhere);
        if wanted { found } else { everywhere & !found }
    }

    /// The places at which a repeated piece takes one character: a class or `.`, also with lookaheads before it.
    fn step(&self, piece: &Piece) -> Option<Places> {
        let Piece::Group(choices) = piece else {
            let is_character = matches!(piece, Piece::Byte(_) | Piece::Any | Piece::Of(_));
            return is_character.then(|| self.fitting(piece, self.inside));
        };
        let [pieces] = choices.as_slice() else { return None };
        let (last, aheads) = pieces.split_last()?;
        if !matches!(last, Piece::Byte(_) | Piece::Any | Piece::Of(_)) {
            return None;
        }
        aheads
            .iter()
            .try_fold(self.fitting(last, self.inside), |places, ahead| match ahead {
                Piece::Ahead(choices, wanted) => Some(places & self.holding(choices, *wanted)),
                _ => None,
            })
    }

    /// The places among `among` with a character behind them that the piece takes.
    fn fitting(&self, piece: &Piece, among: Places) -> Places {
        let among = among & self.inside;
        match piece {
            Piece::Byte(b'/') => among & self.slashes,
            Piece::Byte(b'.') => among & self.dots,
            Piece::Byte(byte) => self.kept(among, |next| next == *byte),
            Piece::Of(NO_SLASH) => among & !self.slashes,
            Piece::Of(taken) => self.kept(among, |next| taken & (1 << next) != 0),
            _ => among,
        }
    }

    fn kept(&self, among: Places, fits: impl Fn(u8) -> bool) -> Places {
        let (mut rest, mut found) = (among, 0);
        while rest != 0 {
            let place = rest.isolate_lowest_one();
            rest ^= place;
            if fits(self.path[place.trailing_zeros() as usize]) {
                found |= place;
            }
        }
        found
    }

    fn end(&self) -> Places {
        1 << self.path.len()
    }
}

/// The places `from` and every place behind them that a run of `taken` places leads to: the addition carries from each
/// of them to the end of its run. The path is shorter than `Places`, so nothing carries out of it.
fn run_through(from: Places, taken: Places) -> Places {
    (((from & taken) + taken) ^ taken) | from
}

/// Where the fewest to most rounds of a step lead, one round at a time.
fn rounds(from: Places, (fewest, most): (u32, u32), step: impl Fn(Places) -> Places) -> Places {
    let mut found = if fewest == 0 { from } else { 0 };
    let mut places = from;
    for round in 1..=most {
        places = step(places);
        if round >= fewest {
            places &= !found;
            found |= places;
        }
        if places == 0 {
            break;
        }
    }
    found
}
