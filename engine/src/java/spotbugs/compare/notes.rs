//! What SpotBugs notes for the two values of a comparison it reports, and which pattern the comparison is.
use super::kinds;
use super::values::{Hit, Kept, Note, Origin, Value, Walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

impl<'a> Walk<'_, 'a> {
    pub fn holder(&self, value: u32) -> Option<String> {
        self.env
            .locals
            .iter()
            .find(|local| local.value == value)
            .map(|local| local.name.to_string())
    }

    /// What SpotBugs notes for one compared value: none for an unnamed one.
    pub fn note(&self, value: u32) -> Option<Note> {
        if let Some(name) = self.holder(value) {
            return Some(Note::Local(name));
        }
        match &self.origins[value as usize] {
            Origin::Field(name, declaring, _) => Some(Note::Field(name.clone(), declaring.clone())),
            Origin::Call(label) => Some(Note::Method(label.clone())),
            Origin::Boxed(inner) => Some(match (self.holder(*inner), &self.origins[*inner as usize]) {
                (_, Origin::Unboxed(object)) => match self.holder(*object) {
                    Some(name) => Note::Named(name),
                    None => Note::Method("Boolean.booleanValue()".to_string()),
                },
                (Some(name), _) => Note::Named(name),
                (None, Origin::Field(name, declaring, _)) => Note::Field(name.clone(), declaring.clone()),
                (None, Origin::Call(label)) => Note::Method(label.clone()),
                _ => Note::Method("Boolean.valueOf(boolean)".to_string()),
            }),
            _ => None,
        }
    }

    fn kept(&self, value: u32) -> Option<(Note, Kept)> {
        match &self.origins[value as usize] {
            Origin::Field(_, _, Kept::No) => None,
            Origin::Field(name, declaring, kept) => Some((Note::Field(name.clone(), declaring.clone()), *kept)),
            _ => None,
        }
    }

    /// Notes a reference comparison between two values when SpotBugs would report it.
    pub fn compared(&mut self, node: Node<'a>, left: &Value, right: &Value) {
        if !self.wanted.contains(&node.id()) {
            return;
        }
        let null = |value: &Value| self.origins[value.0 as usize] == Origin::Null || value.1 == Some(Type::Null);
        if null(left) || null(right) {
            return;
        }
        let Some(hit) = self.hit(left, right) else { return };
        let kept = self
            .kept(left.0)
            .or_else(|| self.kept(right.0))
            .filter(|_| matches!(hit, Hit::Boolean | Hit::Boxed(_)));
        let hit = match (hit, &kept) {
            (Hit::Boxed(kind), Some((_, Kept::Constant))) => Hit::Constant(kind),
            (hit, _) => hit,
        };
        let notes = if let Some((field, _)) = kept {
            vec![field]
        } else {
            let mut notes: Vec<Note> = [right.0, left.0]
                .into_iter()
                .filter_map(|value| self.note(value))
                .collect();
            notes.dedup_by(|one, two| match (&*one, &*two) {
                (Note::Local(a) | Note::Named(a), Note::Local(b) | Note::Named(b)) => a == b,
                _ => one == two,
            });
            notes
        };
        self.found.push((node, notes, hit));
    }

    fn hit(&self, left: &Value, right: &Value) -> Option<Hit> {
        if super::boolean_pair(self.context, left.1.as_ref(), right.1.as_ref()) {
            return Some(Hit::Boolean);
        }
        match super::pairs::classify(self.context, left.1.as_ref(), right.1.as_ref())? {
            super::pairs::Pair::Strings => {
                let (pattern, priority) = kinds::priority(
                    self.kinds.get(&left.0).copied(),
                    self.kinds.get(&right.0).copied(),
                    self.public,
                )?;
                (priority <= 2).then_some(Hit::Strings(pattern, priority))
            }
            super::pairs::Pair::Boxed(kind) => Some(Hit::Boxed(kind)),
            super::pairs::Pair::Unrelated(priority) => {
                Some(Hit::Unrelated(priority, right.1.clone()?, left.1.clone()?))
            }
        }
    }
}
