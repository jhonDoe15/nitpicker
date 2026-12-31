//! Sets of places in a path as bits: one machine number pair for a short path, four words for a longer one.
use std::ops::{Add, BitAnd, BitOr, BitXor, Not};

pub(super) trait Places:
    Copy
    + PartialEq
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Add<Output = Self>
{
    const BITS: usize;
    const NONE: Self;
    /// Only the place `place`, which is below `BITS`.
    fn at(place: usize) -> Self;
    /// Each place one further, and one back.
    fn up(self) -> Self;
    fn down(self) -> Self;
    /// The last place first.
    fn reversed(self) -> Self;
    /// The first of the places, and where it is.
    fn lowest(self) -> Self;
    fn first(self) -> usize;

    /// The places before `end`.
    fn below(end: usize) -> Self {
        (0..end).fold(Self::NONE, |found, place| found | Self::at(place))
    }
}

impl Places for u128 {
    const BITS: usize = u128::BITS as usize;
    const NONE: u128 = 0;

    fn at(place: usize) -> u128 {
        1 << place
    }

    fn up(self) -> u128 {
        self << 1
    }

    fn down(self) -> u128 {
        self >> 1
    }

    fn reversed(self) -> u128 {
        self.reverse_bits()
    }

    fn lowest(self) -> u128 {
        self.isolate_lowest_one()
    }

    fn first(self) -> usize {
        self.trailing_zeros() as usize
    }

    fn below(end: usize) -> u128 {
        (1 << end) - 1
    }
}

const WORDS: usize = 4;
const WORD: usize = u64::BITS as usize;

/// The lowest word first.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Wide([u64; WORDS]);

impl Wide {
    fn each(self, other: Wide, join: impl Fn(u64, u64) -> u64) -> Wide {
        Wide(std::array::from_fn(|word| join(self.0[word], other.0[word])))
    }
}

impl BitAnd for Wide {
    type Output = Wide;

    fn bitand(self, other: Wide) -> Wide {
        self.each(other, |one, two| one & two)
    }
}

impl BitOr for Wide {
    type Output = Wide;

    fn bitor(self, other: Wide) -> Wide {
        self.each(other, |one, two| one | two)
    }
}

impl BitXor for Wide {
    type Output = Wide;

    fn bitxor(self, other: Wide) -> Wide {
        self.each(other, |one, two| one ^ two)
    }
}

impl Not for Wide {
    type Output = Wide;

    fn not(self) -> Wide {
        Wide(self.0.map(|word| !word))
    }
}

impl Add for Wide {
    type Output = Wide;

    fn add(self, other: Wide) -> Wide {
        let mut carry = false;
        Wide(std::array::from_fn(|word| {
            let (sum, first) = self.0[word].overflowing_add(other.0[word]);
            let (sum, second) = sum.overflowing_add(u64::from(carry));
            carry = first || second;
            sum
        }))
    }
}

impl Places for Wide {
    const BITS: usize = WORDS * WORD;
    const NONE: Wide = Wide([0; WORDS]);

    fn at(place: usize) -> Wide {
        let mut words = [0; WORDS];
        words[place / WORD] = 1 << (place % WORD);
        Wide(words)
    }

    fn up(self) -> Wide {
        Wide(std::array::from_fn(|word| {
            let carried = if word == 0 { 0 } else { self.0[word - 1] >> (WORD - 1) };
            (self.0[word] << 1) | carried
        }))
    }

    fn down(self) -> Wide {
        Wide(std::array::from_fn(|word| {
            let carried = self.0.get(word + 1).map_or(0, |next| next << (WORD - 1));
            (self.0[word] >> 1) | carried
        }))
    }

    fn reversed(self) -> Wide {
        Wide(std::array::from_fn(|word| self.0[WORDS - 1 - word].reverse_bits()))
    }

    fn lowest(self) -> Wide {
        let mut words = [0; WORDS];
        if let Some(word) = self.0.iter().position(|word| *word != 0) {
            words[word] = self.0[word].isolate_lowest_one();
        }
        Wide(words)
    }

    fn first(self) -> usize {
        let word = self.0.iter().position(|word| *word != 0);
        word.map_or(Self::BITS, |word| word * WORD + self.0[word].trailing_zeros() as usize)
    }
}
