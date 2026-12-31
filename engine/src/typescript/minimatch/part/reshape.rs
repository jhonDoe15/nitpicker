//! Flattens groups in groups, and ends the members of a `!(a)` with what follows it.
use super::{Part, Tree};

const FLATTENINGS: usize = 11;

/// Whether a group of kind `outer` can take over the members of a group of kind `inner` that is all of a member.
fn adopts(outer: char, inner: char) -> bool {
    match outer {
        '!' | '@' => inner == '@',
        '?' => matches!(inner, '?' | '@'),
        '*' => matches!(inner, '*' | '+' | '?' | '@'),
        _ => matches!(inner, '+' | '@'),
    }
}

/// The same, when an empty member is added for it.
fn adopts_with_empty(outer: char, inner: char) -> bool {
    match outer {
        '!' | '@' => inner == '?',
        '+' => matches!(inner, '?' | '*'),
        _ => false,
    }
}

pub(super) fn nests_freely(outer: char, inner: char) -> bool {
    adopts(outer, inner) || adopts_with_empty(outer, inner) || (outer, inner) == ('?', '?')
}

/// The kind of a group whose only member is a group: `+(?(a))` is `*(a)`.
fn replaced_by(outer: char, inner: char) -> Option<char> {
    match (outer, inner) {
        ('!', '!') => Some('@'),
        ('?', '*' | '+') | ('+', '?' | '*') => Some('*'),
        ('@', _) => Some(inner),
        _ => None,
    }
}

impl Tree {
    /// The group that is all of a member, with its kind.
    fn only_group(&self, part: &Part) -> Option<(usize, char)> {
        let Part::Node(member) = part else { return None };
        let member = &self.nodes[*member];
        match (member.kind, &member.parts[..]) {
            (None, [Part::Node(inner)]) => Some((*inner, self.nodes[*inner].kind?)),
            _ => None,
        }
    }

    fn take_over(&mut self, node: usize, inner: usize) -> Vec<Part> {
        let parts = self.nodes[inner].parts.clone();
        for part in &parts {
            if let Part::Node(id) = part {
                self.nodes[*id].parent = Some(node);
            }
        }
        parts
    }

    pub(super) fn flatten(&mut self, node: usize) {
        for _ in 0..FLATTENINGS {
            let (mut is_done, mut at) = (true, 0);
            while let Some(part) = self.nodes[node].parts.get(at).cloned() {
                if let Part::Node(id) = part {
                    self.flatten(id);
                }
                is_done &= !self.flatten_part(node, at, &part);
                at += 1;
            }
            if is_done || self.nodes[node].kind.is_none() {
                return;
            }
        }
    }

    fn flatten_part(&mut self, node: usize, at: usize, part: &Part) -> bool {
        let (Some(kind), Some((inner, inner_kind))) = (self.nodes[node].kind, self.only_group(part)) else {
            return false;
        };
        let with_empty = adopts_with_empty(kind, inner_kind);
        if adopts(kind, inner_kind) || with_empty {
            if with_empty {
                let blank = self.add(None, Some(inner));
                self.nodes[blank].parts.push(Part::Text(String::new()));
                self.nodes[inner].parts.push(Part::Node(blank));
            }
            let parts = self.take_over(node, inner);
            self.nodes[node].parts.splice(at..=at, parts);
            return true;
        }
        let replaced = replaced_by(kind, inner_kind).filter(|_| self.nodes[node].parts.len() == 1);
        if let Some(replaced) = replaced {
            let parts = self.take_over(node, inner);
            let node = &mut self.nodes[node];
            (node.kind, node.parts, node.is_empty_group) = (Some(replaced), parts, false);
        }
        replaced.is_some()
    }

    fn copy_into(&mut self, node: usize, part: &Part) {
        let copied = match part {
            Part::Text(text) if text.is_empty() => return,
            Part::Text(_) => part.clone(),
            Part::Node(id) => {
                let copy = self.add(self.nodes[*id].kind, Some(node));
                for part in self.nodes[*id].parts.clone() {
                    self.copy_into(copy, &part);
                }
                Part::Node(copy)
            }
        };
        self.nodes[node].parts.push(copied);
    }

    /// Ends each member of a `!(a)` with what follows the group, so that it rejects only a whole segment.
    pub(super) fn fill_negations(&mut self) {
        self.is_filled = true;
        while let Some(negation) = self.negations.pop() {
            if self.nodes[negation].kind != Some('!') {
                continue;
            }
            let mut below = negation;
            while let Some(above) = self.nodes[below].parent {
                if self.nodes[above].kind.is_none() {
                    self.append_rest(negation, above, self.nodes[below].place + 1);
                }
                below = above;
            }
        }
    }

    fn append_rest(&mut self, negation: usize, above: usize, from: usize) {
        let mut at = from;
        while let Some(rest) = self.nodes[above].parts.get(at).cloned() {
            for member in self.nodes[negation].parts.clone() {
                if let Part::Node(member) = member {
                    self.copy_into(member, &rest);
                }
            }
            at += 1;
        }
    }
}
