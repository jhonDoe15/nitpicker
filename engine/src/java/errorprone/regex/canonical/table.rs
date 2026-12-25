//! What `Pattern` knows of each character for CANON_EQ, by JDK version, from `canonical.tsv` (written by
//! `parity/errorprone/CanonicalProbe.java`): one line per non-ASCII BMP code point that is not a plain base
//! character, with its kind, canonical combining class, canonical decomposition, the pair it composes from, and the
//! first and last JDK the line holds for.
use std::collections::HashMap;
use std::sync::OnceLock;

pub(super) const FIRST_JDK: u32 = 21;
pub(super) const LAST_JDK: u32 = 27;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// A character a nonspacing mark after it joins.
    Base,
    /// A nonspacing mark: it joins the character before it.
    Mark,
    /// A character no mark joins.
    Lone,
    /// A character the model does not handle.
    Odd,
}

pub(super) struct Point {
    pub kind: Kind,
    pub class: u8,
    pub decomposed: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Table {
    points: HashMap<u32, Point>,
    composites: HashMap<(u32, u32), u32>,
}

fn hex(text: &str) -> Vec<u32> {
    text.split(' ')
        .filter_map(|part| u32::from_str_radix(part, 16).ok())
        .collect()
}

fn tables() -> &'static Vec<Table> {
    static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut tables: Vec<Table> = (FIRST_JDK..=LAST_JDK).map(|_| Table::default()).collect();
        for line in include_str!("canonical.tsv").lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let [point, kind, class, decomposed, pair, first, last] = parts[..] else {
                continue;
            };
            let (Ok(point), Ok(class), Ok(first), Ok(last)) = (
                u32::from_str_radix(point, 16),
                class.parse::<u8>(),
                first.parse::<u32>(),
                last.parse::<u32>(),
            ) else {
                continue;
            };
            let kind = match kind {
                "m" => Kind::Mark,
                "n" => Kind::Lone,
                "b" => Kind::Base,
                _ => Kind::Odd,
            };
            let pair = hex(pair);
            for jdk in first.max(FIRST_JDK)..=last.min(LAST_JDK) {
                let table = &mut tables[(jdk - FIRST_JDK) as usize];
                table.points.insert(
                    point,
                    Point {
                        kind,
                        class,
                        decomposed: hex(decomposed),
                    },
                );
                if let [first, second] = pair[..] {
                    table.composites.insert((first, second), point);
                }
            }
        }
        tables
    })
}

/// The table of a JDK the data covers.
pub(super) fn table(jdk: u32) -> Option<&'static Table> {
    (FIRST_JDK..=LAST_JDK)
        .contains(&jdk)
        .then(|| &tables()[(jdk - FIRST_JDK) as usize])
}

fn hangul(point: u32) -> bool {
    matches!(point, 0x1100..=0x11ff | 0xa960..=0xa97f | 0xd7b0..=0xd7ff | 0xac00..=0xd7a3)
}

impl Table {
    pub fn kind(&self, point: u32) -> Kind {
        if point < 0x80 {
            let meta = char::from_u32(point).is_some_and(|c| "$()*+.?[\\]^{|}".contains(c));
            let lone = point < 0x20 || point == 0x7f || meta;
            return if lone { Kind::Lone } else { Kind::Base };
        }
        if point > 0xffff || hangul(point) {
            return Kind::Odd;
        }
        self.points.get(&point).map_or(Kind::Base, |known| known.kind)
    }

    pub fn class(&self, point: u32) -> u8 {
        self.points.get(&point).map_or(0, |known| known.class)
    }

    fn composite(&self, first: u32, second: u32) -> Option<u32> {
        self.composites.get(&(first, second)).copied()
    }

    /// The canonical decomposition, in canonical order.
    pub fn decompose(&self, text: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(text.len());
        for point in text {
            match self.points.get(point) {
                Some(known) if !known.decomposed.is_empty() => out.extend(&known.decomposed),
                _ => out.push(*point),
            }
        }
        let mut at = 0;
        while at < out.len() {
            let end = (at..out.len())
                .find(|end| self.class(out[*end]) == 0)
                .unwrap_or(out.len());
            out[at..end].sort_by_key(|point| self.class(*point));
            at = end + 1;
        }
        out
    }

    /// The canonical composition of the decomposition (NFC).
    pub fn compose(&self, text: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::with_capacity(text.len());
        let mut starter: Option<usize> = None;
        let mut last: Option<u8> = None;
        for point in self.decompose(text) {
            let class = self.class(point);
            if let Some(at) = starter {
                let blocked = last.is_some_and(|last| last == 0 || last >= class);
                if let Some(composite) = self.composite(out[at], point).filter(|_| !blocked) {
                    out[at] = composite;
                    continue;
                }
            }
            if class == 0 {
                starter = Some(out.len());
                last = None;
            } else {
                last = Some(class);
            }
            out.push(point);
        }
        out
    }
}
