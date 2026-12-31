use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::indentation::expressions::Place;
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    pub fn switch(&self, id: Id, levels: &Levels) {
        let tree = self.tree;
        self.token(id, "switch", levels);
        self.child_token(Some(id), "LPAREN", "switch lparen", levels);
        if let (Some(open), Some(close)) = (tree.child(id, "LPAREN"), tree.child(id, "RPAREN")) {
            self.closing(open, close, "switch rparen", levels);
        }
        self.child_token(Some(id), "LCURLY", "switch lcurly", &levels.plus(self.steps.brace));
        let rcurly = tree
            .child(id, "LCURLY")
            .map_or_else(|| levels.clone(), |open| self.adjusted(open, levels));
        let cases = levels.plus(self.steps.case);
        for &child in tree.children(id) {
            match tree.kind(child) {
                "EXPR" => {
                    self.part(child, "switch", levels, 0);
                    self.nested(child, &Place::code(levels.clone()));
                }
                "CASE_GROUP" | "SWITCH_RULE" => self.case(child, &cases),
                _ => {}
            }
        }
        self.child_token(Some(id), "RCURLY", "switch rcurly", &rcurly);
    }

    fn case(&self, id: Id, levels: &Levels) {
        let inside = levels.plus(self.steps.basic);
        if let Some(arrow) = self.tree.child(id, "LAMBDA").filter(|arrow| self.leads(*arrow)) {
            let further = Levels::one(self.line_indent(id) + WRAP);
            if !further.reaches(self.column_of(arrow)) {
                self.note(self.tree.token(arrow).start, "lambda", false, &further);
            }
        }
        for &child in self.tree.children(id) {
            match self.tree.kind(child) {
                "LITERAL_CASE" | "LITERAL_DEFAULT" => {
                    let indent = self.indent_at(self.start_line(child));
                    let is_below = self
                        .tree
                        .parent(id)
                        .is_some_and(|switch| self.line_of(switch) != self.start_line(child));
                    if is_below && self.opens(self.start(child)).is_none() && !levels.accepts(indent) {
                        self.report(self.start(child), indent, "'case' child", levels);
                    }
                    self.stated(child, "case", levels, false);
                    self.nested(child, &Place::code(inside.clone()));
                }
                "SLIST" if self.tree.kind(id) == "CASE_GROUP" => self.case_group(id, child, levels, &inside),
                "LITERAL_THROW" => self.nested(child, &Place::code(levels.plus(WRAP))),
                "SLIST" => self.block(child, "block", levels, &self.inside_block(child, levels)),
                "EXPR" => {
                    let further = levels.plus(WRAP);
                    if self.opens(self.start(child)).is_some() {
                        self.stated(child, "lambda", &further, false);
                    }
                    self.nested(
                        child,
                        &Place {
                            base: levels.clone(),
                            ..Place::code(further)
                        },
                    );
                }
                _ => {}
            }
        }
    }

    /// The statements after `case 1:`. When they start on another line than the first label of their group, each
    /// counts as code that starts where its line does.
    fn case_group(&self, id: Id, statements: Id, levels: &Levels, inside: &Levels) {
        let is_led = self
            .tree
            .first(statements)
            .is_some_and(|first| self.start_line(first) != self.start_line(id));
        for &statement in self.tree.children(statements) {
            let is_apart = self.opens(self.start(statement)).is_none();
            if is_apart && (is_led || self.is_local_type(statement)) {
                self.beside(statement, "block", inside);
            }
            let call = self.tree.first(statement);
            if let Some(call) = call.filter(|call| is_apart && self.is_call_statement(statement, *call)) {
                self.call(call, &Levels::one(self.indent_at(self.start_line(statement))));
                continue;
            }
            match self.tree.kind(statement) {
                "SLIST" => self.block(statement, "block", levels, &self.inside_block(statement, levels)),
                "EXPR" | "VARIABLE_DEF" | "LITERAL_RETURN" | "LITERAL_THROW" | "LITERAL_BREAK" | "LITERAL_CONTINUE"
                    if !is_led =>
                {
                    self.contents(statement, inside);
                }
                _ => self.statement(statement, "block", inside),
            }
        }
    }
}
