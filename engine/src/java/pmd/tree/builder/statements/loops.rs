//! Loops.
use super::super::{Builder, fields, find};
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn looped(&mut self, parent: u32, node: Node<'t>) {
        match node.kind() {
            "while_statement" => {
                let id = self.at(parent, "WhileStatement", node);
                self.condition(id, node);
                self.stmt_in(id, node, "body");
            }
            "do_statement" => {
                let id = self.at(parent, "DoStatement", node);
                self.stmt_in(id, node, "body");
                self.condition(id, node);
            }
            "for_statement" => self.for_statement(parent, node),
            _ => self.for_each(parent, node),
        }
    }

    fn for_statement(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "ForStatement", node);
        let inits = fields(node, "init");
        if let Some(init) = self.around(id, "ForInit", &inits) {
            if inits[0].kind() == "local_variable_declaration" {
                if let Some(last) = fields(inits[0], "declarator").last() {
                    self.node(init).end = last.end_byte();
                }
                self.local(init, inits[0], &[]);
            } else {
                self.expression_list(init, &inits);
            }
        }
        if let Some(condition) = node.field("condition") {
            self.expr(id, condition);
        }
        let updates = fields(node, "update");
        if let Some(update) = self.around(id, "ForUpdate", &updates) {
            self.expression_list(update, &updates);
        }
        self.stmt_in(id, node, "body");
    }

    fn expression_list(&mut self, parent: u32, parts: &[Node<'t>]) {
        if let Some(id) = self.around(parent, "StatementExpressionList", parts) {
            for part in parts {
                self.expr(id, *part);
            }
            self.set_size(id);
        }
    }

    fn for_each(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "ForeachStatement", node);
        let declaration = self.local(id, node, &[]);
        let first = find(node, "modifiers").or(node.field("type")).unwrap_or(node);
        self.node(declaration).start = first.start_byte();
        self.node(declaration).source = None;
        if let Some(value) = node.field("value") {
            self.expr(id, value);
        }
        self.stmt_in(id, node, "body");
    }
}
