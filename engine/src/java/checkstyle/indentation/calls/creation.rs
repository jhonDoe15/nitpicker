use super::super::{Indentation, Levels, WRAP};
use super::arrays::ARRAY;
use crate::java::checkstyle::indentation::expressions::Place;
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    pub fn creation(&self, id: Id, place: &Place) {
        let tree = self.tree;
        let is_led = self.leads(id)
            && self
                .above(id)
                .is_some_and(|above| matches!(tree.kind(above), "LITERAL_RETURN" | "LITERAL_THROW"));
        if (is_led || self.is_receiver_of_result(id)) && !place.is_further && !place.is_argument {
            self.creation(
                id,
                &Place {
                    levels: place.levels.plus(WRAP),
                    is_further: true,
                    ..place.clone()
                },
            );
            return;
        }
        if self.leads(id) && !place.levels.reaches(self.column_of(id)) {
            self.note(tree.token(id).start, "new", false, &place.levels);
        }
        let is_level = self.starts_at_indent(id) && (self.leads(id) || !place.is_argument);
        let levels = if is_level {
            place.levels.clone()
        } else {
            Levels::one(self.line_indent(id))
        };
        for &child in tree.children(id) {
            match tree.kind(child) {
                "LPAREN" => self.token(child, "new lparen", &levels),
                "ELIST" => {
                    let inside = levels.plus(WRAP);
                    let first = tree.first(child).and_then(|first| match tree.kind(first) {
                        "EXPR" => tree
                            .children(first)
                            .iter()
                            .copied()
                            .find(|part| tree.kind(*part) != "LPAREN"),
                        _ => Some(first),
                    });
                    let is_led = |first: Id| {
                        tree.kind(first) != "LITERAL_NEW"
                            && (self.leads(first)
                                || tree.previous(first).is_some() && self.is_line_start(self.start(child)))
                    };
                    if first.is_some_and(is_led) {
                        self.rest(child, "new", &inside);
                    }
                    self.nested(child, &Place::argument(inside));
                }
                "OBJBLOCK" => self.anonymous(child, &levels),
                "ARRAY_INIT" => self.array(child, ARRAY),
                "RPAREN" | "ARRAY_DECLARATOR" => {}
                _ => self.rest(child, "new", &levels),
            }
        }
    }

    /// Whether an object that a `return` or a `throw` starts with is used right away.
    fn is_receiver_of_result(&self, id: Id) -> bool {
        let tree = self.tree;
        let mut above = std::iter::successors(tree.parent(id), |above| tree.parent(*above));
        let root = above.find(|above| !matches!(tree.kind(*above), "DOT" | "METHOD_CALL"));
        tree.parent_kind(id) == "DOT"
            && root.is_some_and(|root| matches!(tree.parent_kind(root), "LITERAL_RETURN" | "LITERAL_THROW"))
    }

    /// Whether the number of characters before an object on its line is the indentation of the line. That is where
    /// a line starts when it is indented with spaces. With tabs, only an object further on the line can match.
    fn starts_at_indent(&self, id: Id) -> bool {
        let start = self.tree.token(id).start;
        self.tree.text[self.starts[self.line(start)]..start]
            .encode_utf16()
            .count()
            == self.line_indent(id)
    }

    fn anonymous(&self, body: Id, levels: &Levels) {
        let base = levels;
        let inside = base.join(&base.plus(self.steps.basic));
        let braces = inside.or(base.min() + WRAP);
        self.child_token(
            Some(body),
            "LCURLY",
            "object def lcurly",
            &braces.plus(self.steps.brace),
        );
        let is_closed = self.tree.child(body, "RCURLY").is_some_and(|close| self.leads(close));
        let members = if is_closed { braces.clone() } else { inside };
        let members = self.moved(body, &braces, members.plus(self.steps.basic));
        let is_on_line = self
            .tree
            .child(body, "RCURLY")
            .is_some_and(|close| self.line_of(close) == self.line_of(body));
        for &member in self
            .tree
            .children(body)
            .iter()
            .filter(|member| self.tree.kind(**member) == "VARIABLE_DEF")
        {
            let indent = self.indent_at(self.start_line(member));
            if self.start_line(member) != self.line_of(body) {
                self.first_child(member, "object def", &members);
            } else if !is_on_line && !members.accepts(indent) {
                self.report(self.start(member), indent, "'object def' child", &members);
            }
        }
        self.members(body, &members);
        self.child_token(Some(body), "RCURLY", "object def rcurly", &self.adjusted(body, &braces));
    }
}
