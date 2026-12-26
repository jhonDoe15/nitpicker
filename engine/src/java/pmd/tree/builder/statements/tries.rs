//! `try` statements: their resources, `catch` clauses and `finally`.
use super::super::{Builder, Marks, find, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn try_statement(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "TryStatement", node);
        if let Some(resources) = node.field("resources") {
            let list = self.at(id, "ResourceList", resources);
            for kid in code_children(resources) {
                self.resource(list, kid);
            }
            self.set_size(list);
        }
        for kid in code_children(node) {
            match kid.kind() {
                "block" => self.block(id, kid),
                "catch_clause" => self.catch_clause(id, kid),
                "finally_clause" => {
                    let clause = self.at(id, "FinallyClause", kid);
                    if let Some(body) = find(kid, "block") {
                        self.block(clause, body);
                    }
                }
                _ => {}
            }
        }
    }

    fn resource(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "Resource", node);
        let is_wrapped = node.kind() == "resource";
        let declares = is_wrapped && node.field("name").is_some();
        if declares {
            self.local(id, node, &["final"]);
        } else {
            let inner = code_children(node).first().copied().filter(|_| is_wrapped);
            self.expr(id, inner.unwrap_or(node));
        }
        self.set(id, "ConciseResource", flag(!declares));
    }

    fn catch_clause(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "CatchClause", node);
        if let Some(parameter) = find(node, "catch_formal_parameter") {
            self.catch_parameter(id, parameter);
        }
        if let Some(body) = node.field("body") {
            self.block(id, body);
        }
    }

    fn catch_parameter(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "CatchParameter", node);
        let effective = self.modifiers(id, node, &[]);
        let types = find(node, "catch_type").map_or_default(code_children);
        self.set(id, "Multicatch", flag(types.len() > 1));
        self.types_together(id, "UnionType", &types);
        if let Some(name) = node.field("name") {
            let marks = Marks::local("package", effective.contains(&"final"));
            self.variable(id, name, None, marks);
            self.set(id, "Name", text(self.text(name)));
        }
        self.set(id, "Visibility", text("package"));
    }
}
