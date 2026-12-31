use super::requests::{Alt, Part};
use super::routes::Segment;
use crate::typescript::server_actions::is_id;

pub struct Address {
    pub segments: Vec<Segment>,
    pub shown: Vec<String>,
}

#[derive(Default)]
struct Piece {
    parts: Vec<Option<String>>,
    name: String,
    holds_slash: bool,
}

impl Piece {
    fn text(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(Some(last)) => last.push_str(text),
            _ if !text.is_empty() => self.parts.push(Some(text.to_string())),
            _ => {}
        }
    }

    fn segment(&self) -> Option<(Segment, String)> {
        let shown: String = self.parts.iter().map(|part| part.as_deref().unwrap_or("*")).collect();
        let segment = match self.parts.as_slice() {
            [] => return None,
            [Some(text)] => Segment::Text(text.clone()),
            [None] if is_id(&self.name) => Segment::Id,
            parts => Segment::Glob(parts.to_vec(), !self.holds_slash),
        };
        Some((segment, shown))
    }
}

pub fn address(alternative: &Alt) -> Option<Address> {
    let is_empty = |part: &&Part| matches!(part, Part::Text(text) if text.is_empty());
    let written: Vec<&Part> = alternative.parts.iter().filter(|part| !is_empty(part)).collect();
    let mut parts = written.as_slice();
    if parts.first() == Some(&&Part::Origin) {
        parts = &parts[1..];
    }
    let Some(Part::Text(start)) = parts.first().copied() else {
        return None;
    };
    if !start.starts_with('/') || start.starts_with("//") {
        return None;
    }
    let mut pieces = vec![Piece::default()];
    'parts: for part in parts {
        match *part {
            Part::Text(text) => {
                let end = text.find(['?', '#']);
                for (at, between) in text[..end.unwrap_or(text.len())].split('/').enumerate() {
                    if at > 0 {
                        pieces.push(Piece::default());
                    }
                    pieces.last_mut()?.text(between);
                }
                if end.is_some() {
                    break 'parts;
                }
            }
            Part::Value { name, is_single } => {
                let piece = pieces.last_mut()?;
                piece.parts.push(None);
                piece.name.clone_from(name);
                piece.holds_slash |= !is_single;
            }
            Part::Origin => return None,
        }
    }
    let is_relative = |piece: &Piece| matches!(piece.parts.as_slice(), [Some(text)] if text == "." || text == "..");
    if pieces.iter().any(is_relative) {
        return None;
    }
    let (segments, shown): (Vec<Segment>, Vec<String>) = pieces.iter().filter_map(Piece::segment).unzip();
    matches!(segments.first(), Some(Segment::Text(_))).then_some(Address { segments, shown })
}

impl Address {
    pub fn written(&self) -> String {
        format!("/{}", self.shown.join("/"))
    }

    pub fn below(&self, base_path: &str) -> Option<&[Segment]> {
        let mut segments = self.segments.as_slice();
        for name in base_path.split('/').filter(|name| !name.is_empty()) {
            let (first, rest) = segments.split_first()?;
            if !matches!(first, Segment::Text(text) if text == name) {
                return None;
            }
            segments = rest;
        }
        Some(segments)
    }
}
