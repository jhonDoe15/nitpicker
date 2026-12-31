use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::indentation::expressions::Place;
use crate::java::checkstyle::tree::Id;

pub const ARRAY: &str = "array initialization";

impl Indentation<'_, '_> {
    /// The array of a declaration or an expression, with the name its reports give it.
    pub fn array(&self, id: Id, name: &str) {
        let is_led = |parent: &Id| {
            self.leads(id) || matches!(self.tree.kind(*parent), "LITERAL_NEW" | "ANNOTATION_MEMBER_VALUE_PAIR")
        };
        let line = self.tree.parent(id).filter(is_led).unwrap_or(id);
        let level = Levels::one(self.line_indent(line));
        let braces = level.or(level.min() + WRAP);
        self.token(id, &format!("{name} lcurly"), &braces.plus(self.steps.brace));
        self.array_at(
            id,
            name,
            &Array {
                braces: self.adjusted(id, &braces),
                all: level.clone(),
                even: level,
            },
        );
    }

    /// The column of the text after the brace of an array on its line. The count steps over blanks from the character
    /// whose number is the column of the brace, so it stops early on a line that is indented with tabs.
    fn after_brace(&self, id: Id) -> Option<usize> {
        let end = self
            .starts
            .get(self.line_of(id) + 1)
            .map_or(self.tree.text.len(), |next| next - 1);
        let line = self.tree.text[self.starts[self.line_of(id)]..end].trim_end_matches('\r');
        let from = self.column_of(id) + 1;
        let length = line.encode_utf16().count();
        let blanks = line
            .encode_utf16()
            .skip(from)
            .take_while(|unit| matches!(unit, 9 | 12 | 32))
            .count();
        (from + blanks != length).then_some(from + blanks)
    }

    fn array_at(&self, id: Id, name: &str, at: &Array) {
        let tree = self.tree;
        let further = |levels: &Levels| levels.plus(WRAP).join(&levels.plus(self.steps.array));
        let (mut all, mut even) = (further(&at.all), further(&at.even));
        if let Some(first) = self.after_brace(id) {
            let brace = self.column_of(id) + WRAP;
            even = even.or(brace);
            all = all.or(brace).or(first);
        } else if tree.kind(id) == "ANNOTATION_ARRAY_INIT" && self.leads(id) {
            all = all.or(self.column_of(id) + WRAP);
        }
        let inner = Array {
            braces: all.or(even.max() + WRAP),
            all,
            even,
        };
        for &child in tree.children(id) {
            match tree.kind(child) {
                "ARRAY_INIT" | "ANNOTATION_ARRAY_INIT" => {
                    self.token(child, &format!("{name} lcurly"), &inner.braces);
                    self.array_at(child, name, &inner);
                }
                "RCURLY" | "COMMA" => {}
                _ => self.element(child, name, &inner.all),
            }
        }
        self.child_token(Some(id), "RCURLY", &format!("{name} rcurly"), &at.braces);
    }

    /// The arrays in an annotation.
    pub fn annotation(&self, id: Id) {
        for &child in self.tree.children(id) {
            if self.tree.kind(child) == "ANNOTATION_ARRAY_INIT" {
                self.array(child, "annotation array initialization");
            } else {
                self.annotation(child);
            }
        }
    }

    fn element(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        let kind = tree.kind(if tree.kind(id) == "EXPR" {
            tree.first(id).unwrap_or(id)
        } else {
            id
        });
        match kind {
            "LAMBDA" | "METHOD_CALL" => {}
            "ANNOTATION" => {
                self.first_child(id, name, levels);
                self.part(id, name, levels, 0);
                self.annotation(id);
            }
            _ => {
                let lines = self.lines(id);
                for (index, &at) in lines.iter().enumerate() {
                    match index {
                        0 if self.is_line_start(at) && !levels.accepts(self.column(at)) => {
                            self.note(at, name, true, levels)
                        }
                        0 => {}
                        _ => self.at_least(at, name, &levels.plus(WRAP)),
                    }
                }
            }
        }
        self.inner(id, &Place::argument(levels.clone()));
    }
}

/// The levels of an array: those it stands at, those of its braces, and those that count from no element's column.
struct Array {
    all: Levels,
    braces: Levels,
    even: Levels,
}
