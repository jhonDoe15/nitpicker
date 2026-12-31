use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::indentation::expressions::Place;
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    pub fn lambda(&self, id: Id, place: &Place) {
        let tree = self.tree;
        let is_call = |above: &Id| {
            matches!(
                tree.kind(*above),
                "METHOD_CALL" | "LITERAL_NEW" | "LAMBDA" | "ENUM_CONSTANT_DEF"
            )
        };
        let calls = || std::iter::successors(tree.parent(id), |above| tree.parent(*above)).find(is_call);
        let called = calls().filter(|call| place.is_argument && !matches!(tree.kind(*call), "LITERAL_NEW"));
        let Some(holder) = called.or_else(|| self.above(id)) else {
            return;
        };
        let beside = |levels: Levels| place.beside.iter().fold(levels, |levels, beside| levels.join(beside));
        let expected = beside(
            if matches!(tree.kind(holder), "METHOD_CALL" | "SUPER_CTOR_CALL" | "CTOR_CALL") {
                self.arguments(holder)
            } else {
                Levels::one(self.line_indent(holder) + WRAP)
            },
        );
        let start = self.start(id);
        let column = self.indent_at(self.line(start));
        let arrow = self.line_indent(id);
        let is_split = self.line(start) != self.line_of(id);
        let further = match self.is_line_start(start) {
            true => expected.plus(WRAP),
            false => beside(Levels::one(self.line_indent(holder) + WRAP)),
        };
        let is_arrow_far = !is_split || !self.leads(id) || arrow >= further.min();
        let is_far = |at: usize, column: usize| !self.is_line_start(at) || column >= expected.min();
        if !is_far(start, column) {
            self.note(start, "lambda arguments", false, &expected);
        }
        if !is_arrow_far {
            self.note(tree.token(id).start, "lambda", false, &further);
        }
        let is_constant = tree.kind(holder) == "ENUM_CONSTANT_DEF";
        let levels = if self.line(start) == self.line_of(holder) && !is_constant {
            if is_split && self.leads(id) && is_arrow_far {
                further.or(column).or(arrow)
            } else {
                beside(if self.leads(id) {
                    Levels::one(column)
                } else {
                    Levels::one(column).or(arrow)
                })
            }
        } else if is_constant && !self.is_line_start(start) {
            if column < expected.min() {
                expected.or(column).or(column + WRAP)
            } else {
                expected.or(column)
            }
        } else if !matches!(tree.kind(holder), "METHOD_CALL" | "SUPER_CTOR_CALL" | "CTOR_CALL")
            && !self.is_line_start(start)
        {
            Levels::one(self.line_indent(holder)).or(column)
        } else if is_far(start, column) && is_arrow_far {
            expected.or(column).or(arrow)
        } else {
            expected.clone()
        };
        match tree.last(id).filter(|body| tree.kind(*body) == "SLIST") {
            Some(body) => self.block(body, "block", &levels, &self.inside_block(body, &levels)),
            None => {
                let is_level = self.line(start) == self.line_of(holder) || is_far(start, column);
                let leading = levels.plus(if is_level { WRAP } else { 0 });
                self.nested(
                    id,
                    &Place {
                        body: Some((levels, leading.clone())),
                        ..Place::argument(leading)
                    },
                );
            }
        }
    }
}
