use super::{Pair, tokens};

struct Span {
    line: usize,
    start: usize,
    end: usize,
}

fn spans(side: &[(&str, usize)]) -> Vec<Span> {
    let mut found: Vec<Span> = Vec::new();
    for (index, (_, line)) in side.iter().enumerate() {
        match found.last_mut() {
            Some(last) if last.line == *line => last.end = index + 1,
            _ => found.push(Span {
                line: *line,
                start: index,
                end: index + 1,
            }),
        }
    }
    found
}

fn keys(side: &[(&str, usize)], spans: &[Span]) -> Vec<String> {
    let texts = |span: &Span| {
        side[span.start..span.end]
            .iter()
            .map(|token| token.0)
            .collect::<Vec<_>>()
            .join("\0")
    };
    spans.iter().map(texts).collect()
}

pub fn aligned(left: &[(&str, usize)], right: &[(&str, usize)], max_edits: usize) -> Option<Vec<Pair>> {
    let (left_lines, right_lines) = (spans(left), spans(right));
    let mut matched = tokens(&keys(left, &left_lines), &keys(right, &right_lines), max_edits)?;
    matched.push((left_lines.len(), right_lines.len()));
    let texts = |side: &[(&str, usize)]| side.iter().map(|token| token.0.to_string()).collect::<Vec<_>>();
    let mut pairs = Vec::new();
    let mut previous = (0, 0);
    for (one, other) in matched {
        let bounds = |lines: &[Span], index: usize, total: usize| {
            lines.get(index).map_or((total, total), |span| (span.start, span.end))
        };
        let (left_start, left_end) = bounds(&left_lines, one, left.len());
        let (right_start, right_end) = bounds(&right_lines, other, right.len());
        let gap = tokens(
            &texts(&left[previous.0..left_start]),
            &texts(&right[previous.1..right_start]),
            max_edits,
        );
        pairs.extend(
            gap.unwrap_or_default()
                .into_iter()
                .map(|(a, b)| (previous.0 + a, previous.1 + b)),
        );
        pairs.extend((0..left_end - left_start).map(|at| (left_start + at, right_start + at)));
        previous = (left_end, right_end);
    }
    Some(pairs)
}
