//! refa's character environments (`Pc(flags)`): the predefined sets for UTF-16 or Unicode mode, with or without
//! ignoring case, and the case folding that goes with them.
use super::CharSet;
use super::tables::{Folding, UNICODE, UTF16};
use std::sync::LazyLock;

pub struct Env {
    pub max: u32,
    pub all: CharSet,
    pub empty: CharSet,
    pub line_terminator: CharSet,
    pub non_line_terminator: CharSet,
    pub space: CharSet,
    pub non_space: CharSet,
    pub digit: CharSet,
    pub non_digit: CharSet,
    pub word: CharSet,
    pub non_word: CharSet,
    /// The case folding when case is ignored.
    pub folding: Option<&'static Folding>,
}

const LINE_TERMINATORS: [(u32, u32); 3] = [(0x0a, 0x0a), (0x0d, 0x0d), (0x2028, 0x2029)];
const SPACES: [(u32, u32); 10] = [
    (0x09, 0x0d),
    (0x20, 0x20),
    (0xa0, 0xa0),
    (0x1680, 0x1680),
    (0x2000, 0x200a),
    (0x2028, 0x2029),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x3000, 0x3000),
    (0xfeff, 0xfeff),
];
const WORD: [(u32, u32); 4] = [(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)];

fn env(unicode: bool, ignore_case: bool) -> Env {
    let max = if unicode { 0x10ffff } else { 0xffff };
    let line_terminator = CharSet::of(max, LINE_TERMINATORS);
    let space = CharSet::of(max, SPACES);
    let digit = CharSet::of(max, [(0x30, 0x39)]);
    let basic = CharSet::of(max, WORD);
    let word = if unicode && ignore_case {
        UNICODE.with_variants(&basic)
    } else {
        basic
    };
    let folding: Option<&'static Folding> = match (ignore_case, unicode) {
        (false, _) => None,
        (true, true) => Some(&UNICODE),
        (true, false) => Some(&UTF16),
    };
    Env {
        max,
        all: CharSet::all(max),
        empty: CharSet::empty(max),
        non_line_terminator: line_terminator.negate(),
        line_terminator,
        non_space: space.negate(),
        space,
        non_digit: digit.negate(),
        digit,
        non_word: word.negate(),
        word,
        folding,
    }
}

static ENVS: LazyLock<[Env; 4]> =
    LazyLock::new(|| [env(false, false), env(false, true), env(true, false), env(true, true)]);

/// `Pc(flags)`: the environment of `u` or `v` (Unicode) and `i`.
pub fn of(unicode: bool, ignore_case: bool) -> &'static Env {
    &ENVS[usize::from(unicode) * 2 + usize::from(ignore_case)]
}
