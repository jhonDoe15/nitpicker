//! The words of the rules, one table per part of the rule set.
mod first;
mod second;
mod third;

use super::Needs;

type Words = &'static [(&'static str, Needs)];

pub const TABLES: &[Words] = &[
    first::runtime::WORDS,
    first::values::WORDS,
    second::answers::WORDS,
    second::libraries::WORDS,
    second::resources::WORDS,
    second::secrets::WORDS,
    second::tests::WORDS,
    third::tests::WORDS,
    third::values::WORDS,
    third::typed::WORDS,
];
