//! Where the pieces of an expression lead from a set of places in a path. A whole set moves at once: a character class
//! is the set of the places it fits, a repeated one is an addition whose carries run through the places it fits, and
//! a lookahead is the set of the places it holds at, found by following its pieces backwards.
use super::places::Places;
use super::{Choices, Piece};

/// Every character but the slash, which most classes picomatch writes come down to.
const NO_SLASH: u128 = !(1 << b'/');

/// One path, with the places of the characters that nearly every expression asks for.
pub(super) struct Line<'p, P> {
    path: &'p [u8],
    slashes: P,
    dots: P,
    /// Every place with a character behind it.
    inside: P,
}

impl<P: Places> Line<'_, P> {
    /// For an ASCII path with fewer characters than `P` has places.
    pub(super) fn new(path: &[u8]) -> Line<'_, P> {
        let places = |wanted: u8| {
            let bits = path.iter().enumerate();
            bits.filter(|(_, byte)| **byte == wanted)
                .fold(P::NONE, |found, (at, _)| found | P::at(at))
        };
        Line {
            path,
            slashes: places(b'/'),
            dots: places(b'.'),
            inside: P::below(path.len()),
        }
    }

    /// Where the pieces, one after the other, lead from the places `from`.
    pub(super) fn all(&self, pieces: &[Piece], from: P) -> P {
        let mut places = from;
        for piece in pieces {
            if places == P::NONE {
                break;
            }
            places = self.one(piece, places);
        }
        places
    }

    fn one(&self, piece: &Piece, from: P) -> P {
        match piece {
            Piece::Byte(_) | Piece::Any | Piece::Of(_) => self.fitting(piece, from).up(),
            Piece::Start => from & P::at(0),
            Piece::End => from & self.end(),
            Piece::Group(choices) => choices
                .iter()
                .fold(P::NONE, |found, pieces| found | self.all(pieces, from)),
            Piece::Ahead(choices, wanted) => from & self.holding(choices, *wanted),
            Piece::Repeat(piece, fewest, u32::MAX) if let Some(taken) = self.step(piece) => {
                let first = if *fewest == 0 { from } else { (from & taken).up() };
                run_through(first, taken)
            }
            Piece::Repeat(piece, fewest, most) => rounds(from, (*fewest, *most), |places| self.one(piece, places)),
        }
    }

    /// The places from which the pieces, one after the other, lead to one of the places `to`.
    fn all_back(&self, pieces: &[Piece], to: P) -> P {
        pieces
            .iter()
            .rev()
            .fold(to, |places, piece| self.one_back(piece, places))
    }

    fn one_back(&self, piece: &Piece, to: P) -> P {
        match piece {
            Piece::Byte(_) | Piece::Any | Piece::Of(_) => self.fitting(piece, to.down()),
            Piece::Start => to & P::at(0),
            Piece::End => to & self.end(),
            Piece::Group(choices) => self.any_back(choices, to),
            Piece::Ahead(choices, wanted) => to & self.holding(choices, *wanted),
            Piece::Repeat(piece, fewest, u32::MAX) if let Some(taken) = self.step(piece) => {
                let first = if *fewest == 0 { to } else { to.down() & taken };
                run_through(first.reversed(), taken.up().reversed()).reversed()
            }
            Piece::Repeat(piece, fewest, most) => rounds(to, (*fewest, *most), |places| self.one_back(piece, places)),
        }
    }

    fn any_back(&self, choices: &Choices, to: P) -> P {
        choices
            .iter()
            .fold(P::NONE, |found, pieces| found | self.all_back(pieces, to))
    }

    /// The places at which a lookahead for the choices, or for none of them, holds.
    fn holding(&self, choices: &Choices, wanted: bool) -> P {
        let everywhere = self.inside | self.end();
        let found = self.any_back(choices, everywhere);
        if wanted { found } else { everywhere & !found }
    }

    /// The places at which a repeated piece takes one character: a class or `.`, also with lookaheads before it.
    fn step(&self, piece: &Piece) -> Option<P> {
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
    fn fitting(&self, piece: &Piece, among: P) -> P {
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

    fn kept(&self, among: P, fits: impl Fn(u8) -> bool) -> P {
        let (mut rest, mut found) = (among, P::NONE);
        while rest != P::NONE {
            let place = rest.lowest();
            rest = rest ^ place;
            if fits(self.path[place.first()]) {
                found = found | place;
            }
        }
        found
    }

    fn end(&self) -> P {
        P::at(self.path.len())
    }
}

/// The places `from` and every place behind them that a run of `taken` places leads to: the addition carries from each
/// of them to the end of its run. The path has fewer characters than `P` has places, so nothing carries out.
fn run_through<P: Places>(from: P, taken: P) -> P {
    (((from & taken) + taken) ^ taken) | from
}

/// Where the fewest to most rounds of a step lead, one round at a time.
fn rounds<P: Places>(from: P, (fewest, most): (u32, u32), step: impl Fn(P) -> P) -> P {
    let mut found = if fewest == 0 { from } else { P::NONE };
    let mut places = from;
    for round in 1..=most {
        places = step(places);
        if round >= fewest {
            places = places & !found;
            found = found | places;
        }
        if places == P::NONE {
            break;
        }
    }
    found
}
