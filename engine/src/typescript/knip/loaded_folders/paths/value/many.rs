//! Several texts that one expression may be.
use super::super::text::{Tail, Text, is_data};
use super::Texts;

const MAX_TEXTS: usize = 64;
const MAX_LENGTH: usize = 4096;

pub fn unknown() -> Texts {
    vec![Text::unknown()]
}

/// One text that stands for all of them: what they start with, up to a folder, and then anything.
fn widened(texts: Texts) -> Texts {
    let Some(first) = texts.first() else {
        return texts;
    };
    if texts.iter().any(|text| text.start != first.start) {
        return vec![Text::unknown_path()];
    }
    let shared = texts.iter().fold(first.fixed.as_str(), |shared, text| {
        let same = shared
            .char_indices()
            .zip(text.fixed.chars())
            .take_while(|((_, one), other)| one == other);
        &shared[..same.last().map_or(0, |((at, letter), _)| at + letter.len_utf8())]
    });
    let folder = &shared[..shared.rfind('/').map_or(0, |at| at + 1)];
    let is_name = |text: &Text| text.tail != Tail::Deep && !text.fixed[folder.len()..].contains('/');
    let ending = |text: &Text| {
        if text.tail == Tail::None {
            text.fixed.clone()
        } else {
            text.end.clone()
        }
    };
    let is_all_data = texts.iter().all(|text| is_data(&ending(text)));
    let widest = Text {
        fixed: folder.to_string(),
        tail: if texts.iter().all(is_name) {
            Tail::Name
        } else {
            Tail::Deep
        },
        end: if is_all_data { ending(first) } else { String::new() },
        from_process: texts.iter().all(|text| text.from_process),
        start: first.start.clone(),
    };
    vec![widest]
}

fn limited(texts: Texts) -> Texts {
    if texts.len() > MAX_TEXTS { widened(texts) } else { texts }
}

/// Every text of the one with every text of the other.
pub fn each(left: Texts, right: &Texts, combine: impl Fn(Text, Text) -> Text) -> Texts {
    if left.len() * right.len() > MAX_TEXTS {
        return each(widened(left), &widened(right.clone()), combine);
    }
    let mut found = Texts::new();
    for one in &left {
        for other in right {
            let whole = combine(one.clone(), other.clone());
            let whole = if whole.fixed.len() + whole.end.len() > MAX_LENGTH {
                Text::unknown_path()
            } else {
                whole
            };
            if !found.contains(&whole) {
                found.push(whole);
            }
        }
    }
    found
}

/// The texts of either.
pub fn both(mut left: Texts, right: Texts) -> Texts {
    for text in right {
        if !left.contains(&text) {
            left.push(text);
        }
    }
    limited(left)
}
