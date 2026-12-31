//! The order of modifiers.
use super::input::{Input, Kind};

const ORDER: [&str; 14] = [
    "public",
    "protected",
    "private",
    "abstract",
    "default",
    "static",
    "sealed",
    "non-sealed",
    "final",
    "transient",
    "volatile",
    "synchronized",
    "native",
    "strictfp",
];

struct Modifier {
    rank: usize,
    first: usize,
    last: usize,
}

/// Moves over one token, or over the three of `non-sealed`, which palantir-java-format takes for other words.
fn next(input: &Input, at: &mut usize, is_palantir: bool) -> Option<Modifier> {
    let of = |token: usize| input.tokens.get(token).map_or("", |token| input.of(token.tok));
    let first = *at;
    *at += 1;
    let name = if of(first) == "non" && !is_palantir {
        *at += 1;
        if of(first + 1) != "-" {
            return None;
        }
        *at += 1;
        if of(first + 2) == "sealed" {
            "non-sealed"
        } else {
            return None;
        }
    } else {
        of(first)
    };
    let rank = ORDER.iter().position(|modifier| *modifier == name)?;
    (input.toks[input.tokens[first].tok].kind == Kind::Word).then_some(Modifier {
        rank,
        first,
        last: *at - 1,
    })
}

fn replacement(input: &Input, modifiers: &[Modifier]) -> String {
    let mut ranks: Vec<usize> = modifiers.iter().map(|modifier| modifier.rank).collect();
    ranks.sort_unstable();
    let mut text = String::new();
    for (at, (rank, modifier)) in ranks.iter().zip(modifiers).enumerate() {
        if at > 0 {
            input.tokens[modifier.first]
                .before
                .iter()
                .for_each(|tok| text.push_str(input.of(*tok)));
        }
        text.push_str(ORDER[*rank]);
        if at + 1 < modifiers.len() {
            input.tokens[modifier.last]
                .after
                .iter()
                .for_each(|tok| text.push_str(input.of(*tok)));
        }
    }
    text
}

/// The text with its modifiers in order; nothing when they are.
pub fn ordered(input: &Input, is_palantir: bool) -> Option<String> {
    let mut text = String::new();
    let mut taken = 0;
    let mut at = 0;
    while at < input.tokens.len() {
        let mut modifiers = Vec::new();
        while let Some(modifier) = (at < input.tokens.len())
            .then(|| next(input, &mut at, is_palantir))
            .flatten()
        {
            modifiers.push(modifier);
        }
        if modifiers.is_sorted_by_key(|modifier| modifier.rank) {
            continue;
        }
        let start = input.toks[input.tokens[modifiers[0].first].tok].start;
        text.push_str(&input.text[taken..start]);
        text.push_str(&replacement(input, &modifiers));
        taken = input.toks[input.tokens[modifiers[modifiers.len() - 1].last].tok].end;
    }
    text.push_str(&input.text[taken..]);
    (taken > 0).then_some(text)
}
