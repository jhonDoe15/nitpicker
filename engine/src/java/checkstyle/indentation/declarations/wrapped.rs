use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    /// Checks the code of a declaration for wrapped lines. After annotations, the first line start of the declaration
    /// itself is not a wrapped line.
    pub fn wrapped_declaration(&self, id: Id, end: usize) {
        let tree = self.tree;
        let start = self.start(id);
        let indent = self.indent_at(self.line(start));
        let modifiers = tree.child(id, "MODIFIERS");
        let close = tree.child(id, "RPAREN").filter(|_| tree.kind(id) != "RECORD_DEF");
        let mut lines: Vec<Id> = self
            .leaders_between(start, close.map_or(end, |close| tree.token(close).start))
            .collect();
        if lines
            .first()
            .is_none_or(|first| self.line_of(*first) != self.line(start))
        {
            lines.insert(0, id);
        }
        let annotations = modifiers.map_or(&[][..], |modifiers| tree.children(modifiers));
        if annotations
            .first()
            .is_some_and(|first| tree.kind(*first) == "ANNOTATION")
        {
            for &annotation in annotations
                .iter()
                .filter(|modifier| tree.kind(**modifier) == "ANNOTATION")
            {
                let (first, after) = self.extents[annotation];
                let before = lines.partition_point(|leader| self.line_of(*leader) < self.line(first));
                let held = lines.partition_point(|leader| tree.token(*leader).start < after);
                let held = held.min(lines.len().saturating_sub(1)).max(before);
                for leader in lines
                    .drain(before..held)
                    .filter(|leader| self.line_of(*leader) != self.line(first))
                {
                    self.wrapped_line(leader, self.line_indent(annotation) + WRAP);
                }
            }
        }
        for &leader in lines.iter().skip(1) {
            self.wrapped_line(leader, indent + WRAP);
        }
        if let Some(throws) = tree.child(id, "LITERAL_THROWS") {
            let modifier = annotations
                .iter()
                .find(|modifier| tree.kind(**modifier) != "ANNOTATION")
                .copied();
            let named = modifier.or_else(|| tree.child(id, "TYPE").and_then(|kind| tree.first(kind)));
            let named = named.or_else(|| tree.child(id, "IDENT")).unwrap_or(id);
            self.throws(throws, self.line_indent(named) + self.steps.throws);
        }
        if let Some(modifiers) = modifiers {
            self.annotation(modifiers);
        }
        for &parameter in tree
            .child(id, "PARAMETERS")
            .map_or(&[][..], |parameters| tree.children(parameters))
        {
            if let Some(modifiers) = tree.child(parameter, "MODIFIERS") {
                self.annotation(modifiers);
            }
        }
    }

    /// The lines that start in the exceptions of a method, or with `throws`, stand at least at a level.
    fn throws(&self, id: Id, level: usize) {
        let (start, end) = self.extents[id];
        if self.leads(id) && self.column_of(id) < level {
            self.note(start, "throws", false, &Levels::one(level));
        }
        self.wrapped(start, end, level);
    }
}
