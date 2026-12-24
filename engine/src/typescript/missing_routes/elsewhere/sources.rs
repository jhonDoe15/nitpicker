use crate::typescript::missing_routes::routes::Segment;
use fancy_regex::Regex;

pub struct Source {
    pieces: Vec<Piece>,
}

enum Piece {
    One(Regex),
    Many(usize),
}

fn split(source: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut depth = 0usize;
    for character in source.trim_start_matches('/').chars() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '/' if depth == 0 => {
                pieces.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = pieces.last_mut() {
            last.push(character);
        }
    }
    pieces.retain(|piece| !piece.is_empty());
    pieces
}

pub fn pattern(piece: &str) -> String {
    let mut found = String::new();
    let mut rest = piece.chars().peekable();
    while let Some(character) = rest.next() {
        match character {
            ':' => {
                while rest.peek().is_some_and(|next| next.is_alphanumeric() || *next == '_') {
                    rest.next();
                }
                if rest.peek() != Some(&'(') {
                    found.push_str("[^/]+");
                }
            }
            '(' => {
                let mut depth = 1;
                found.push('(');
                for next in rest.by_ref() {
                    depth += match next {
                        '(' => 1,
                        ')' => -1,
                        _ => 0,
                    };
                    found.push(next);
                    if depth == 0 {
                        break;
                    }
                }
            }
            '*' => found.push_str(".*"),
            '?' | '+' => found.push(character),
            other => found.push_str(&fancy_regex::escape(&other.to_string())),
        }
    }
    found
}

impl Source {
    pub fn of(source: &str) -> Option<Source> {
        let pieces = split(source).into_iter().map(|piece| {
            let is_open = piece == "(.*)" || piece == "*";
            if is_open || piece.starts_with(':') && piece.ends_with('*') {
                return Some(Piece::Many(0));
            }
            if piece.starts_with(':') && piece.ends_with('+') || piece.contains("(.*)") || piece.contains(".*)") {
                return Some(Piece::Many(usize::from(!piece.ends_with('?'))));
            }
            Regex::new(&format!("^(?:{})$", pattern(&piece))).ok().map(Piece::One)
        });
        pieces.collect::<Option<Vec<Piece>>>().map(|pieces| Source { pieces })
    }

    pub fn covers(&self, segments: &[Segment]) -> bool {
        covers(&self.pieces, segments)
    }
}

fn covers(pieces: &[Piece], segments: &[Segment]) -> bool {
    match pieces.split_first() {
        None => segments.is_empty(),
        Some((Piece::Many(least), rest)) => {
            (*least..=segments.len()).any(|taken| covers(rest, &segments[taken..]))
        }
        Some((Piece::One(expected), rest)) => segments.split_first().is_some_and(|(segment, after)| {
            let fits = match segment {
                Segment::Text(text) => expected.is_match(text).unwrap_or(true),
                _ => true,
            };
            fits && covers(rest, after)
        }),
    }
}
