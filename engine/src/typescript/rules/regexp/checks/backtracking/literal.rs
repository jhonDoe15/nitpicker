//! `charToLiteral` of scslre: refa's `JS.toLiteral` of one character class with no flags asked for, so refa picks
//! the `i` flag itself where it makes the class shorter.
use super::super::super::analysis::Flags;
use super::super::super::analysis::chars::tables::{Folding, UNICODE, UTF16};
use super::super::super::analysis::chars::{CharSet, env, print};
use std::sync::LazyLock;

static UTF16_NON_ASCII_VARYING: LazyLock<CharSet> = LazyLock::new(|| {
    UTF16
        .varying
        .without(&CharSet::of(0xffff, [(0x41, 0x5a), (0x61, 0x7a)]))
});

/// What refa's `getIgnoreCaseFlag` makes of one class.
#[derive(PartialEq)]
pub enum Choice {
    DontCare,
    Beneficial,
    Forbidden,
}

/// `getIgnoreCaseFlag` of one class: the class has none or all case-varying characters (or, in a UTF-16 pattern,
/// only differs from `\w` in ASCII), else the `i` flag helps when the class holds every case variant of them and is
/// forbidden when it does not.
pub fn ignore_case_choice(set: &CharSet, unicode: bool) -> Choice {
    let folding: &Folding = if unicode { &UNICODE } else { &UTF16 };
    if set.is_disjoint_with(&folding.varying) || set.is_superset_of(&folding.varying) {
        return Choice::DontCare;
    }
    if !unicode {
        let word = &env::of(false, true).word;
        let non_ascii = &*UTF16_NON_ASCII_VARYING;
        let word_alike = set.is_disjoint_with(word) || set.is_superset_of(word);
        if (word_alike && set.is_disjoint_with(non_ascii)) || set.is_superset_of(non_ascii) {
            return Choice::DontCare;
        }
    }
    if *set == folding.with_variants(set) {
        Choice::Beneficial
    } else {
        Choice::Forbidden
    }
}

/// The source of the literal for the set.
pub fn char_literal(set: &CharSet) -> String {
    let unicode = set.max == 0x10ffff;
    let ignore_case = ignore_case_choice(set, unicode) == Choice::Beneficial;
    let flags = Flags {
        ignore_case,
        unicode,
        ..Flags::default()
    };
    print::source(set, flags)
}
