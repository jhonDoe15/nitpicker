mod block;
mod keyword;
mod switch;

use super::expressions::Place;
use super::{Indentation, Levels};
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    fn is_call_statement(&self, id: Id, first: Id) -> bool {
        self.tree.kind(id) == "EXPR" && self.tree.kind(first) == "METHOD_CALL"
    }

    pub fn statement(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        match tree.kind(id) {
            "RCURLY" | "SEMI" | "COMMA" => {}
            "EXPR" | "LITERAL_RETURN" | "LITERAL_THROW" | "LITERAL_BREAK" | "LITERAL_CONTINUE" => {
                self.stated(id, name, levels, false);
                self.contents(id, levels);
            }
            "LITERAL_YIELD" => self.result(id, levels),
            "SUPER_CTOR_CALL" | "CTOR_CALL" => self.constructor(id, name, levels),
            "LITERAL_ASSERT" => self.nested(id, &Place::code(levels.clone())),
            "VARIABLE_DEF" => {
                self.first_child(id, name, levels);
                self.contents(id, levels);
            }
            "SLIST" => self.free_block(id, levels),
            "LITERAL_IF" => self.keyword(id, "if", levels),
            "LITERAL_ELSE" => self.keyword(id, "else", levels),
            "LITERAL_FOR" => self.keyword(id, "for", levels),
            "LITERAL_WHILE" => self.keyword(id, "while", levels),
            "LITERAL_DO" => self.keyword(id, "do..while", levels),
            "LITERAL_TRY" => self.keyword(id, "try", levels),
            "LITERAL_CATCH" => self.keyword(id, "catch", levels),
            "LITERAL_FINALLY" => self.keyword(id, "finally", levels),
            "LITERAL_SYNCHRONIZED" => self.keyword(id, "synchronized", levels),
            "LITERAL_SWITCH" => self.switch(id, levels),
            "LABELED_STAT" => self.label(id, levels),
            _ => self.declaration(id, levels),
        }
    }

    /// What a statement holds that has no statements in it.
    fn contents(&self, id: Id, levels: &Levels) {
        match self.tree.first(id).filter(|call| self.is_call_statement(id, *call)) {
            Some(call) => self.call(call, levels),
            None if self.tree.kind(id) == "VARIABLE_DEF" => self.variable(id, levels),
            None => self.nested(id, &Place::code(levels.clone())),
        }
    }

    pub fn first_child(&self, id: Id, name: &str, levels: &Levels) {
        self.opening(self.start(id), name, levels);
    }

    /// The result of a switch: `yield` stands at a level and the lines after it at least there.
    fn result(&self, id: Id, levels: &Levels) {
        self.token(id, "yield", levels);
        self.part(id, "yield", levels, 0);
        self.nested(id, &Place::code(levels.clone()));
    }

    fn label(&self, id: Id, levels: &Levels) {
        let basic = self.steps.basic;
        let before = Levels::one(levels.min().saturating_sub(basic));
        if let Some(label) = self.tree.first(id) {
            self.first_child(label, "label", &before.join(levels));
        }
        for &statement in self
            .tree
            .children(id)
            .iter()
            .skip(1)
            .filter(|part| self.tree.kind(**part) != "SEMI")
        {
            let further = levels.join(&levels.plus(basic));
            let indent = self.indent_at(self.start_line(statement));
            if !further.accepts(indent) {
                self.report(self.start(statement), indent, "'label' child", &further);
            }
            if self
                .tree
                .first(statement)
                .is_some_and(|first| self.tree.kind(first) == "METHOD_CALL")
            {
                self.stated(statement, "label", &further, false);
            } else {
                self.statement(statement, "label", &further);
            }
        }
    }
}
