//! Steps over tokens that take a bracketed group as one.
use super::{At, Source, Span};

/// A token, or a group from bracket to bracket.
#[derive(Clone, Copy)]
pub struct Step {
    /// The first token of the step: its opening bracket when it is a group.
    pub index: At,
    /// One past its last token.
    pub end: At,
    pub group: bool,
}

/// What a token changes about the depth of `<` and `>`.
pub fn angle_step(text: &str) -> i32 {
    match text {
        "<" => 1,
        ">" => -1,
        _ => 0,
    }
}

impl Source<'_> {
    pub fn forward(&self, from: At) -> impl Iterator<Item = Step> + '_ {
        let mut next = from;
        std::iter::from_fn(move || {
            let index = next;
            if index >= self.len() {
                return None;
            }
            let partner = self.partner(index);
            let group = partner > index;
            next = if group { partner + 1 } else { index + 1 };
            Some(Step {
                index,
                end: next,
                group,
            })
        })
    }

    /// The steps from `last` down. The index of a step is its last token, and `end` its first.
    pub fn backward(&self, last: At) -> impl Iterator<Item = Step> + '_ {
        let mut next = last;
        std::iter::from_fn(move || {
            let index = next;
            if index < 0 {
                return None;
            }
            let partner = self.partner(index);
            let group = matches!(self.text(index), ")" | "]" | "}") && partner >= 0 && partner < index;
            let end = if group { partner } else { index };
            next = end - 1;
            Some(Step { index, end, group })
        })
    }

    /// The parts between the commas of a span, commas inside brackets and type arguments aside.
    pub fn split(&self, span: Span) -> Vec<Span> {
        let mut parts = Vec::new();
        let (mut start, mut angle) = (span.from, 0);
        for step in self.forward(span.from).take_while(|step| step.index < span.to) {
            let text = self.text(step.index);
            angle += angle_step(text);
            if text == "," && angle <= 0 {
                parts.push(Span::new(start, step.index));
                start = step.index + 1;
            }
        }
        if start < span.to {
            parts.push(Span::new(start, span.to));
        }
        parts
    }

    /// The tokens of a span outside the brackets it opens.
    pub fn top_level(&self, span: Span) -> impl Iterator<Item = At> + '_ {
        self.forward(span.from)
            .map(|step| step.index)
            .take_while(move |index| *index < span.to)
    }

    /// The first name of the dotted chain that ends at `last`.
    pub fn chain_start(&self, last: At) -> At {
        let mut start = last;
        while self.text(start - 1) == "." && self.is_name(start - 2) {
            start -= 2;
        }
        start
    }
}
