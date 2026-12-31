use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    /// A block in braces, with the levels of its braces before their adjustment and those of its statements.
    pub fn block(&self, id: Id, name: &str, levels: &Levels, inside: &Levels) {
        self.braced(
            id,
            name,
            &levels.plus(if self.leads(id) { self.steps.brace } else { 0 }),
            inside,
        );
    }

    pub fn braced(&self, id: Id, name: &str, braces: &Levels, inside: &Levels) {
        self.held(id, name, braces, inside);
        self.within(id, name, braces, inside);
    }

    /// The first check of a block: its opening brace and where its statements start.
    pub fn held(&self, id: Id, name: &str, braces: &Levels, inside: &Levels) {
        self.token(id, &format!("{name} lcurly"), braces);
        let end = self.tree.child(id, "RCURLY").map(|close| self.line_of(close));
        let is_try = matches!(name, "try" | "catch" | "finally");
        let is_beside = |statement: Id| {
            let is_first = is_try && self.start_line(statement) == self.line_of(id) && !self.is_local_type(statement);
            self.opens(self.start(statement)).is_none() && end != Some(self.line_of(id)) && !is_first
        };
        for &statement in self.tree.children(id) {
            if is_beside(statement) {
                self.beside(statement, name, inside);
            }
            let is_apart = self.is_apart(statement, end != Some(self.line_of(id)));
            match self.tree.kind(statement) {
                "EXPR" | "LITERAL_RETURN" | "LITERAL_THROW" | "LITERAL_BREAK" | "LITERAL_CONTINUE" => {
                    self.stated(statement, name, inside, is_apart);
                }
                "LITERAL_YIELD" if is_apart => self.stated(statement, name, inside, true),
                "VARIABLE_DEF" => self.first_child(statement, name, inside),
                _ => {}
            }
        }
    }

    /// What the statements of a block hold, and its closing brace.
    fn within(&self, id: Id, name: &str, braces: &Levels, inside: &Levels) {
        let end = self.tree.child(id, "RCURLY").map(|close| self.line_of(close));
        for &statement in self.tree.children(id) {
            let is_apart = self.is_apart(statement, end != Some(self.line_of(id)));
            match self
                .tree
                .first(statement)
                .filter(|call| is_apart && self.is_call_statement(statement, *call))
            {
                Some(call) => self.call(call, &Levels::one(self.indent_at(self.start_line(statement)))),
                None => self.statement(statement, name, inside),
            }
        }
        self.child_token(Some(id), "RCURLY", &format!("{name} rcurly"), braces);
    }

    /// The levels of a closing brace: those of the opening one, moved like it when that one starts a line.
    pub fn adjusted(&self, open: Id, levels: &Levels) -> Levels {
        if self.leads(open) {
            levels.plus(self.steps.brace)
        } else {
            levels.clone()
        }
    }

    fn inside(&self, id: Id, levels: &Levels) -> Levels {
        let is_closed = self.tree.child(id, "RCURLY").is_some_and(|close| self.leads(close));
        if is_closed {
            levels.inside(self.steps.basic, WRAP)
        } else {
            levels.plus(self.steps.basic)
        }
    }

    /// The levels of the statements in the block of another statement or a declaration.
    pub fn inside_block(&self, id: Id, levels: &Levels) -> Levels {
        let inside = self.inside(id, levels);
        self.moved(id, levels, inside)
    }

    /// The levels inside braces, `inside` unless the opening one starts its line.
    pub fn moved(&self, id: Id, levels: &Levels, inside: Levels) -> Levels {
        match (self.leads(id), levels.is_one()) {
            (false, _) => inside,
            (true, true) => inside.join(&levels.plus(self.steps.brace + self.steps.basic)),
            (true, false) => self.opened(id, &levels.plus(self.steps.brace)),
        }
    }

    /// The levels inside a brace that starts its line: one step after the first level, or after the brace.
    pub fn opened(&self, id: Id, levels: &Levels) -> Levels {
        Levels::one(levels.min()).or(self.column_of(id)).plus(self.steps.basic)
    }

    /// A block that belongs to no other statement. Its braces move only below a label and in the body of a
    /// lambda or a switch rule.
    pub fn free_block(&self, id: Id, levels: &Levels) {
        let owner = self.tree.parent(id).map(|body| self.tree.parent_kind(body));
        if matches!(owner, Some("LAMBDA" | "SWITCH_RULE")) || self.tree.parent_kind(id) == "LABELED_STAT" {
            self.block(id, "block", levels, &self.inside_block(id, levels));
        } else if levels.is_one() {
            self.braced(id, "block", levels, &levels.plus(self.steps.basic));
        } else {
            let inside = if self.leads(id) {
                self.opened(id, levels)
            } else {
                self.inside(id, levels)
            };
            self.braced(id, "block", levels, &inside);
        }
    }

    /// A statement after other code on its line counts as code that starts where the line does.
    pub fn beside(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        let indent = self.indent_at(self.start_line(id));
        let at = self.start(id);
        let report = |subject: &str, levels: &Levels| {
            if !levels.accepts(indent) {
                self.report(at, indent, &format!("'{subject}' child"), levels);
            }
        };
        match tree.kind(id) {
            "EXPR" | "VARIABLE_DEF" | "LITERAL_RETURN" | "LITERAL_THROW" | "LITERAL_BREAK" | "LITERAL_CONTINUE"
            | "SUPER_CTOR_CALL" | "CTOR_CALL" => report(name, levels),
            "LABELED_STAT" => {
                let allowed = levels.or(levels.min() + self.steps.basic);
                if !allowed.accepts(indent) {
                    let labeled = tree.children(id).get(1).map_or(at, |part| self.start(*part));
                    self.report(labeled, indent, "'label' child", &allowed);
                }
            }
            _ if self.is_local_type(id) => {
                if tree
                    .child(id, "MODIFIERS")
                    .is_none_or(|modifiers| tree.children(modifiers).is_empty())
                {
                    self.type_name(id, at, indent, levels);
                }
            }
            _ => {}
        }
    }

    /// Whether a statement of a block over several lines follows other code on its line.
    fn is_apart(&self, id: Id, is_long: bool) -> bool {
        is_long && self.opens(self.start(id)).is_none()
    }

    pub fn is_local_type(&self, id: Id) -> bool {
        matches!(
            self.tree.kind(id),
            "CLASS_DEF" | "INTERFACE_DEF" | "ENUM_DEF" | "RECORD_DEF"
        )
    }
}
