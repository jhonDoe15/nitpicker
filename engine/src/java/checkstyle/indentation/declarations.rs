mod wrapped;

use super::expressions::Place;
use super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    pub fn unit(&self, unit: Id) {
        for &id in self.tree.children(unit) {
            match self.tree.kind(id) {
                "PACKAGE_DEF" => self.header(id, "package def"),
                "IMPORT" => self.header(id, "import"),
                _ => self.declaration(id, &Levels::one(0)),
            }
        }
    }

    fn header(&self, id: Id, name: &str) {
        if self
            .tree
            .child(id, "ANNOTATIONS")
            .is_some_and(|annotations| !self.tree.children(annotations).is_empty())
        {
            return;
        }
        self.token(id, name, &Levels::one(0));
        let end = self
            .tree
            .last(id)
            .map_or(self.extents[id].1, |semicolon| self.tree.token(semicolon).start);
        self.wrapped(self.start(id), end, self.line_indent(id) + WRAP);
    }

    /// A member of a type, or a type of its own.
    pub fn declaration(&self, id: Id, levels: &Levels) {
        match self.tree.kind(id) {
            "CLASS_DEF" => self.type_declaration(id, "class def", levels),
            "INTERFACE_DEF" => self.type_declaration(id, "interface def", levels),
            "ENUM_DEF" => self.type_declaration(id, "enum def", levels),
            "RECORD_DEF" => self.type_declaration(id, "record def", levels),
            "ANNOTATION_DEF" => self.type_declaration(id, "annotation def", levels),
            "METHOD_DEF" => self.method(id, "method def", levels),
            "CTOR_DEF" => self.method(id, "ctor def", levels),
            "COMPACT_CTOR_DEF" => self.method(id, "compact ctor def", levels),
            "ANNOTATION_FIELD_DEF" => {
                self.method(id, "annotation field def", levels);
                if let Some(default) = self.tree.child(id, "LITERAL_DEFAULT") {
                    self.annotation(default);
                }
            }
            "VARIABLE_DEF" => self.field(id, levels),
            "STATIC_INIT" => self.initializer(id, "static initialization", levels),
            "INSTANCE_INIT" => self.initializer(id, "block", levels),
            "ENUM_CONSTANT_DEF" => {
                self.constant(id, levels);
                if let Some(body) = self.tree.child(id, "OBJBLOCK") {
                    self.members(body, &levels.plus(self.steps.basic));
                }
            }
            _ => {}
        }
    }

    /// The name of a type without modifiers, for a declaration that starts at a column.
    pub fn type_name(&self, id: Id, at: usize, column: usize, levels: &Levels) {
        let name = match self.tree.kind(id) {
            "CLASS_DEF" => "class",
            "INTERFACE_DEF" => "interface",
            "ENUM_DEF" => "enum",
            _ => "record",
        };
        if let Some(ident) = self.tree.child(id, "IDENT").filter(|_| !levels.accepts(column)) {
            let name_at = self.tree.token(ident).start;
            self.report(
                if self.line(at) == self.line(name_at) {
                    name_at
                } else {
                    at
                },
                column,
                &format!("'{name} def ident'"),
                levels,
            );
        }
    }

    fn type_declaration(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        let Some(body) = tree.child(id, "OBJBLOCK") else { return };
        if !self.modifiers(id, name, levels, true) {
            let keyword = tree.children(id).iter().copied().find(|child| {
                matches!(
                    tree.kind(*child),
                    "LITERAL_CLASS" | "LITERAL_INTERFACE" | "ENUM" | "LITERAL_RECORD"
                )
            });
            let is_annotation = tree.kind(id) == "ANNOTATION_DEF";
            if let Some(keyword) = keyword.filter(|keyword| !is_annotation || self.leads(*keyword)) {
                self.type_name(id, tree.token(keyword).start, self.line_indent(keyword), levels);
            }
        }
        if let Some(at) = tree
            .child(id, "AT")
            .filter(|at| self.leads(*at) && !levels.reaches(self.column_of(*at)))
        {
            self.note(tree.token(at).start, "@", false, &Levels::one(levels.min()));
        }
        self.child_token(
            Some(body),
            "LCURLY",
            &format!("{name} lcurly"),
            &levels.plus(self.steps.brace),
        );
        self.wrapped_declaration(id, tree.token(body).start);
        if let (Some(open), Some(close)) = (tree.child(id, "LPAREN"), tree.child(id, "RPAREN")) {
            self.closing(open, close, &format!("{name} rparen"), levels);
        }
        self.members(body, &self.inside_block(body, levels));
        self.child_token(
            Some(body),
            "RCURLY",
            &format!("{name} rcurly"),
            &self.adjusted(body, levels),
        );
    }

    pub fn members(&self, body: Id, levels: &Levels) {
        for &member in self.tree.children(body) {
            self.declaration(member, levels);
        }
    }

    /// Checks the lines that modifiers start, all of them or only the first, and tells whether there are any.
    fn modifiers(&self, id: Id, name: &str, levels: &Levels, is_each: bool) -> bool {
        let Some(modifiers) = self.tree.child(id, "MODIFIERS") else {
            return false;
        };
        let each = self.tree.children(modifiers);
        for &modifier in &each[..if is_each { each.len() } else { each.len().min(1) }] {
            self.token(modifier, &format!("{name} modifier"), levels);
        }
        !each.is_empty()
    }

    fn method(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        if !self.modifiers(id, name, levels, false) {
            let first = tree
                .children(id)
                .iter()
                .copied()
                .find(|child| tree.kind(*child) != "MODIFIERS");
            let first = first.and_then(|first| {
                if tree.kind(first) == "TYPE" {
                    tree.first(first)
                } else {
                    Some(first)
                }
            });
            if let Some(first) = first {
                self.token(first, &format!("{name} modifier"), levels);
            }
        }
        let body = tree.child(id, "SLIST");
        let end = body
            .or_else(|| tree.last(id))
            .map_or(self.extents[id].1, |body| tree.token(body).start);
        self.child_token(Some(id), "LPAREN", &format!("{name} lparen"), levels);
        let close = tree.child(id, "RPAREN").filter(|_| body.is_some());
        if let (Some(open), Some(close)) = (tree.child(id, "LPAREN"), close) {
            self.closing(open, close, &format!("{name} rparen"), levels);
        }
        self.wrapped_declaration(id, end);
        if let Some(body) = body {
            self.block(body, name, levels, &self.inside_block(body, levels));
        }
    }

    fn initializer(&self, id: Id, name: &str, levels: &Levels) {
        if self.tree.kind(id) == "STATIC_INIT" {
            self.token(id, name, levels);
        }
        if let Some(body) = self.tree.child(id, "SLIST") {
            if self.tree.kind(id) == "INSTANCE_INIT" {
                let is_loose = !levels.is_one() && self.leads(body);
                let inside = if is_loose {
                    self.opened(body, levels)
                } else {
                    self.inside_block(body, levels)
                };
                let inside = if levels.is_one() {
                    levels.plus(self.steps.basic)
                } else {
                    inside
                };
                self.braced(body, "block", levels, &inside);
            } else {
                self.block(body, name, levels, &self.inside_block(body, levels));
            }
        }
    }

    fn field(&self, id: Id, levels: &Levels) {
        self.modifiers(id, "member def", levels, false);
        self.variable(id, levels);
    }

    /// The token under another one that stands furthest left on its line, the first of several.
    fn leftmost(&self, id: Id) -> Option<Id> {
        let each = self
            .tree
            .children(id)
            .iter()
            .flat_map(|child| [Some(*child), self.leftmost(*child)]);
        each.flatten().min_by_key(|token| self.column_of(*token))
    }

    /// The code of a declaration of variables, with what it holds.
    pub fn variable(&self, id: Id, levels: &Levels) {
        let tree = self.tree;
        if tree
            .child(id, "MODIFIERS")
            .is_none_or(|modifiers| tree.children(modifiers).is_empty())
        {
            if let Some(leftmost) = tree.child(id, "TYPE").and_then(|kind| self.leftmost(kind)) {
                self.token(leftmost, "member def type", levels);
            }
        }
        let assign = tree.child(id, "ASSIGN");
        let value = assign.and_then(|assign| tree.first(assign));
        let created = value.and_then(|value| {
            if tree.kind(value) == "EXPR" {
                tree.first(value)
            } else {
                Some(value)
            }
        });
        let is_array = created.is_some_and(|value| {
            tree.kind(value) == "ARRAY_INIT" || self.declares(value) && tree.kind(value) == "LITERAL_NEW"
        });
        if let Some(assign) = assign.filter(|_| is_array) {
            self.inner(assign, &Place::code(levels.clone()));
        }
        let end = tree
            .child(id, "SEMI")
            .map_or(self.extents[id].1, |semicolon| tree.token(semicolon).start);
        self.wrapped_declaration(id, end);
        if let Some(assign) = assign.filter(|_| !is_array) {
            self.inner(assign, &Place::code(levels.clone()));
        }
    }
}
