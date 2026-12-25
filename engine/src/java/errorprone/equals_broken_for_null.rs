//! EqualsBrokenForNull: an `equals(Object)` that reads a member of its parameter where the nullness analysis says the
//! parameter may be null. Error Prone scans the method in source order, skips lambdas, follows locals given the
//! parameter (through casts and parentheses), and skips the condition and `then` branch of an `if` on a final local
//! set to `parameter instanceof ...`.
use super::Context;
use super::equals_methods::{equals_declaration, formals};
use super::fixes::Fix;
use super::flow_nullness::{self, Answer, Nullness};
use super::nodes::name_position;
use super::vars::{self, Named};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{children, named_children};
use crate::java::types::expr::unwrap;
use std::collections::HashSet;
use tree_sitter::Node;

const MESSAGE: &str = "equals() implementation may throw NullPointerException when given null";

struct Scan<'c, 'a> {
    context: &'c Context<'a>,
    incoming: HashSet<usize>,
    implies: HashSet<usize>,
    crash: bool,
    unsure: bool,
}

impl Scan<'_, '_> {
    /// The declaration a plain name stands for, by node id.
    fn variable(&self, name: Node) -> Option<usize> {
        if name.kind() != "identifier" {
            return None;
        }
        match vars::named(self.context, name)? {
            Named::Variable(at) | Named::Other(at) => Some(at.id()),
        }
    }

    /// `findVariable`: the variable under casts and parentheses.
    fn through_casts(&self, mut tree: Node) -> Option<usize> {
        loop {
            match tree.kind() {
                "cast_expression" => tree = tree.child_by_field_name("value")?,
                "parenthesized_expression" => {
                    tree = named_children(tree)
                        .into_iter()
                        .find(|inner| !inner.kind().ends_with("comment"))?
                }
                "identifier" => return self.variable(tree),
                _ => return None,
            }
        }
    }

    fn member(&mut self, object: Node) {
        if self.crash || !self.variable(object).is_some_and(|id| self.incoming.contains(&id)) {
            return;
        }
        match flow_nullness::nullness(self.context, object) {
            Answer::Known(Nullness::Nullable) => self.crash = true,
            Answer::Known(_) => {}
            Answer::Missing | Answer::Unsure => self.unsure = true,
        }
    }

    fn declared(&mut self, declarator: Node) {
        let Some(value) = declarator.child_by_field_name("value") else {
            return;
        };
        let left = value
            .child_by_field_name("left")
            .filter(|_| value.kind() == "instanceof_expression");
        if left
            .and_then(|left| self.variable(left))
            .is_some_and(|id| self.incoming.contains(&id))
            && super::donot::considered_final(self.context, declarator)
        {
            self.implies.insert(declarator.id());
        }
        if self.through_casts(value).is_some_and(|id| self.incoming.contains(&id)) {
            self.incoming.insert(declarator.id());
        }
    }

    fn scan(&mut self, node: Node) {
        match node.kind() {
            "lambda_expression" => return,
            "if_statement" => {
                let condition = node.child_by_field_name("condition").map(unwrap);
                if condition
                    .and_then(|condition| self.variable(condition))
                    .is_some_and(|id| self.implies.contains(&id))
                {
                    if let Some(otherwise) = node.child_by_field_name("alternative") {
                        self.scan(otherwise);
                    }
                    return;
                }
            }
            "field_access" | "method_invocation" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.member(object);
                    self.scan(object);
                    for part in children(node)
                        .into_iter()
                        .filter(|part| Some(*part) != node.child_by_field_name("object"))
                    {
                        self.scan(part);
                    }
                    return;
                }
            }
            "variable_declarator" => self.declared(node),
            _ => {}
        }
        for part in children(node) {
            self.scan(part);
        }
    }
}

pub fn equals_broken_for_null(context: &Context, node: Node) {
    if !equals_declaration(context, node) {
        return;
    }
    let Some(parameter) = formals(node).into_iter().next() else {
        return;
    };
    let mut scan = Scan {
        context,
        incoming: HashSet::from([parameter.id()]),
        implies: HashSet::new(),
        crash: false,
        unsure: false,
    };
    scan.scan(node);
    match (scan.crash, scan.unsure) {
        (false, false) => {}
        (false, true) => context.hand_back("EqualsBrokenForNull", node),
        (true, _) => {
            let name = parameter
                .child_by_field_name("name")
                .map(|name| context.text(name))
                .unwrap_or_default();
            let first = node
                .child_by_field_name("body")
                .and_then(|body| code_children(body).into_iter().next());
            let fixes: Vec<Fix> = first
                .map(|first| {
                    Fix::new().insert(first.start_byte(), format!("if ({name} == null) {{ return false; }}\n"))
                })
                .into_iter()
                .collect();
            context.report_fixed("EqualsBrokenForNull", node, name_position(node), MESSAGE, &fixes);
        }
    }
}
