//! How `Pattern.compile` rewrites a pattern under CANON_EQ before it parses it, worked out by observation
//! (`parity/errorprone/CanonicalProbe.java`). The rewrite reads the raw text: escapes and `\Q...\E` do not protect
//! anything but a bracket. A closed character class has its content composed (NFC), until a class is left open. After
//! a `]` that closes no class, the model does not know how a later `[` reads. Elsewhere each base character with the
//! nonspacing marks after it becomes `(?:...)` of the text as written and the canonically equivalent spellings.
mod table;

use std::collections::HashSet;

use table::{Kind, Table};

/// More marks than this after one base character: the model does not spell out the alternatives.
const MOST_MARKS: usize = 6;
/// More orderings than this to try for one base character: the model does not spell out the alternatives.
const MOST_WORK: usize = 2000;

const BACKSLASH: u32 = '\\' as u32;
const OPEN: u32 = '[' as u32;
const CLOSE: u32 = ']' as u32;

/// The pattern as CANON_EQ rewrites it on this JDK; `None` when the model cannot tell.
pub(super) fn rewrite(text: &[u32], jdk: u32) -> Option<Vec<u32>> {
    let table = table::table(jdk)?;
    if text.iter().any(|point| table.kind(*point) == Kind::Odd) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() * 2);
    let mut classes = true;
    let mut stray = false;
    let mut at = 0;
    while at < text.len() {
        let point = text[at];
        let escaped = (0..at).rev().take_while(|before| text[*before] == BACKSLASH).count() % 2 == 1;
        if point == CLOSE && !escaped {
            classes = false;
            stray = true;
        }
        if point == OPEN && !escaped {
            if stray {
                return None;
            }
            if classes {
                let end = class_end(text, at);
                classes = end.is_some();
                out.push(OPEN);
                if let Some(end) = end {
                    out.extend(table.compose(&text[at + 1..end]));
                    out.push(CLOSE);
                }
                at = end.unwrap_or(at) + 1;
                continue;
            }
        }
        if table.kind(point) == Kind::Lone {
            out.push(point);
            at += 1;
            continue;
        }
        let end = (at + 1..text.len())
            .find(|end| table.kind(text[*end]) != Kind::Mark)
            .unwrap_or(text.len());
        let sequence = &text[at..end];
        let spellings = spellings(table, sequence)?;
        if sequence.len() == 1 && spellings.len() == 1 {
            out.push(point);
        } else {
            push_choice(&mut out, &spellings);
        }
        at = end;
    }
    Some(out)
}

/// Writes `(?:…|…)`, a group that matches any of the spellings.
fn push_choice(out: &mut Vec<u32>, spellings: &[Vec<u32>]) {
    out.extend("(?:".chars().map(u32::from));
    for (index, spelling) in spellings.iter().enumerate() {
        if index > 0 {
            out.push(u32::from('|'));
        }
        out.extend(spelling);
    }
    out.push(u32::from(')'));
}

/// The `]` that closes the class opened at `open`: a bracket after a backslash neither opens nor closes one.
fn class_end(text: &[u32], open: usize) -> Option<usize> {
    let mut depth = 1;
    for at in open + 1..text.len() {
        if text[at - 1] == BACKSLASH {
            continue;
        }
        if text[at] == CLOSE {
            depth -= 1;
            if depth == 0 {
                return Some(at);
            }
        } else if text[at] == OPEN {
            depth += 1;
        }
    }
    None
}

/// The text as written, then each ordering of the decomposed marks that keeps marks of one combining class in
/// order, each followed by the spellings that start from the composed form (NFC) of the base and its next mark, when
/// that differs from the two.
fn spellings(table: &Table, sequence: &[u32]) -> Option<Vec<Vec<u32>>> {
    let decomposed = table.decompose(sequence);
    if decomposed.len() > MOST_MARKS + 1 {
        return None;
    }
    let mut speller = Speller {
        table,
        out: vec![sequence.to_vec()],
        seen: HashSet::new(),
        work: 0,
    };
    speller.seen.insert(sequence.to_vec());
    speller.spell(decomposed[0], &decomposed[1..]).then_some(speller.out)
}

struct Speller<'a> {
    table: &'a Table,
    out: Vec<Vec<u32>>,
    seen: HashSet<Vec<u32>>,
    work: usize,
}

impl Speller<'_> {
    /// False when the orderings to try pass `MOST_WORK`.
    fn spell(&mut self, base: u32, marks: &[u32]) -> bool {
        for order in orders(self.table, marks) {
            self.work += 1;
            if self.work > MOST_WORK {
                return false;
            }
            let mut spelling = vec![base];
            spelling.extend(&order);
            if self.seen.insert(spelling.clone()) {
                self.out.push(spelling);
            }
            let Some(first) = order.first() else { continue };
            let composed = self.table.compose(&[base, *first]);
            if composed != [base, *first] {
                let mut marks = composed[1..].to_vec();
                marks.extend(&order[1..]);
                if !self.spell(composed[0], &marks) {
                    return false;
                }
            }
        }
        true
    }
}

/// The orderings of the marks, by the position of each mark picked first, where no mark comes before an earlier one
/// of its combining class.
fn orders(table: &Table, marks: &[u32]) -> Vec<Vec<u32>> {
    if marks.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (at, mark) in marks.iter().enumerate() {
        if marks[..at]
            .iter()
            .any(|earlier| table.class(*earlier) == table.class(*mark))
        {
            continue;
        }
        let rest: Vec<u32> = marks[..at].iter().chain(&marks[at + 1..]).copied().collect();
        for tail in orders(table, &rest) {
            let mut order = vec![*mark];
            order.extend(tail);
            out.push(order);
        }
    }
    out
}

#[cfg(test)]
mod tests;
