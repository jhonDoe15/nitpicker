use super::super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::indentation::expressions::Place;
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    /// A statement that starts with a keyword and holds other statements.
    pub fn keyword(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        self.token(id, name, levels);
        let inside = levels.plus(self.steps.basic);
        let mut conditions = Vec::new();
        let body = tree
            .child(id, "SLIST")
            .map(|body| (body, self.adjusted(body, levels), self.inside_block(body, levels)));
        let part = |child: Id, levels: &Levels| {
            let wrap = if self.start_line(child) == self.line_of(id) {
                0
            } else {
                WRAP
            };
            self.led(child, name, levels, &levels.plus(wrap));
        };
        let is_held_first = matches!(name, "if" | "synchronized");
        if let Some((body, braces, inside)) = body.as_ref().filter(|_| is_held_first) {
            if let (Some(open), Some(close)) = (tree.child(id, "LPAREN"), tree.child(id, "RPAREN")) {
                self.closing(open, close, &format!("{name} rparen"), levels);
            }
            self.held(*body, name, braces, inside);
        }
        for &child in tree.children(id) {
            match tree.kind(child) {
                "LPAREN" => self.token(child, &format!("{name} lparen"), levels),
                "RPAREN" => {
                    let open = tree.child(id, "LPAREN").unwrap_or(child);
                    self.closing(open, child, &format!("{name} rparen"), levels);
                    if let Some((body, braces, inside)) = body.as_ref().filter(|_| !is_held_first) {
                        self.held(*body, name, braces, inside);
                    }
                    if matches!(name, "if" | "for" | "synchronized") {
                        self.wrapped(
                            tree.token(id).start,
                            tree.token(child).start,
                            self.line_indent(id) + WRAP,
                        );
                    }
                    for condition in conditions.drain(..) {
                        self.nested(condition, &Place::code(inside.clone()));
                    }
                    for part in ["FOR_INIT", "FOR_EACH_CLAUSE"] {
                        let variable = tree.child(id, part).and_then(|part| tree.child(part, "VARIABLE_DEF"));
                        if let Some(variable) = variable {
                            self.declaration(variable, &inside);
                        }
                    }
                }
                "DO_WHILE" => self.token(child, &format!("{name} while"), levels),
                "SLIST" => {
                    if let Some((body, braces, inside)) = &body {
                        self.braced(*body, name, braces, inside);
                    }
                }
                "SEMI" | "COMMA" => {}
                "EMPTY_STAT" => self.at_least(self.start(child), name, &inside),
                "LITERAL_IF" if name == "else" && !self.leads(child) => self.keyword(child, "if", levels),
                "LITERAL_ELSE" | "LITERAL_CATCH" | "LITERAL_FINALLY" => self.statement(child, name, levels),
                "RESOURCE_SPECIFICATION" => self.resources(child, levels),
                "FOR_INIT" | "FOR_CONDITION" | "FOR_ITERATOR" if tree.children(child).is_empty() => {
                    if let Some(next) = tree.next(child).filter(|next| self.leads(*next)) {
                        if !inside.reaches(self.column_of(next)) {
                            self.note(tree.token(next).start, name, true, &inside);
                        }
                    }
                }
                "PARAMETER_DEF" => {
                    let further = levels.plus(WRAP);
                    self.first_child(child, name, &further);
                    self.part(child, name, &further, WRAP);
                }
                "FOR_INIT" | "FOR_CONDITION" | "FOR_ITERATOR" | "FOR_EACH_CLAUSE" => {
                    part(child, &inside);
                    conditions.push(child);
                }
                "EXPR"
                    if name == "do..while"
                        && tree.previous(child).is_some_and(|before| tree.kind(before) == "LPAREN") =>
                {
                    self.led(child, name, levels, &levels.plus(WRAP));
                    conditions.push(child);
                }
                "EXPR" if tree.previous(child).is_some_and(|before| tree.kind(before) == "LPAREN") => {
                    part(child, &inside);
                    conditions.push(child);
                }
                "EXPR" | "LITERAL_RETURN" | "LITERAL_THROW" | "LITERAL_BREAK" | "LITERAL_CONTINUE" => {
                    self.at_least(self.start(child), name, &inside);
                    part(child, &inside);
                    self.nested(child, &Place::code(inside.clone()));
                }
                _ => self.statement(child, name, &inside),
            }
        }
    }

    fn resources(&self, id: Id, levels: &Levels) {
        let tree = self.tree;
        let parentheses = levels.or(levels.min() + WRAP);
        if tree
            .child(id, "LPAREN")
            .is_some_and(|open| self.leads(open) && !parentheses.reaches(self.column_of(open)))
        {
            self.child_token(Some(id), "LPAREN", "try lparen", &parentheses);
        }
        let inside = levels.plus(WRAP);
        for &resource in tree
            .child(id, "RESOURCES")
            .map_or(&[][..], |resources| tree.children(resources))
        {
            if tree.kind(resource) == "RESOURCE" {
                let leads = self.is_line_start(self.start(resource));
                let is_dotted = tree.first(resource).is_some_and(|first| tree.kind(first) == "DOT");
                if leads && !is_dotted && !inside.reaches(self.column(self.start(resource))) {
                    self.note(self.start(resource), "try resource", false, &Levels::one(inside.min()));
                }
                let line = if leads {
                    inside.min()
                } else {
                    self.indent_at(self.start_line(resource))
                };
                self.wrapped(self.start(resource), self.extents[resource].1, line + WRAP);
                self.nested(
                    resource,
                    &Place {
                        is_further: true,
                        base: levels.clone(),
                        ..Place::code(levels.plus(WRAP))
                    },
                );
            }
        }
        let close = tree.child(id, "RPAREN").filter(|close| self.leads(*close));
        if let Some(close) = close.filter(|close| !parentheses.reaches(self.column_of(*close))) {
            self.note(tree.token(close).start, "try rparen", false, &parentheses);
        }
    }
}
