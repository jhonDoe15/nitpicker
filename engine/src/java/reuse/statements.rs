//! The statement converters: port of `tree/statements.mts`, one arm per node kind.
use super::context::{Context, Converted};
use super::nodes::{at, code_children, field, grouped, maybe_valued, present, required, text};
use crate::engine::nodes::sitter::fields;
use crate::near::units::{TreeNode, none};
use tree_sitter::Node;

impl Context<'_> {
    fn optional_child(&self, node: Node) -> TreeNode {
        code_children(node).first().map_or_else(none, |child| self.get(*child))
    }

    fn declare(&self, declarator: Node, kind: TreeNode) -> TreeNode {
        let value = field(declarator, "value").map_or_else(none, |value| self.get(value));
        at(
            "declare",
            declarator,
            vec![kind, self.get(required(declarator, "name")), value],
        )
    }

    fn declarations(&self, node: Node) -> Vec<TreeNode> {
        let kind = self.type_node(field(node, "type"));
        fields(node, "declarator")
            .into_iter()
            .map(|declarator| self.declare(declarator, kind.clone()))
            .collect()
    }

    fn for_part(&self, nodes: Vec<Node>) -> Vec<TreeNode> {
        nodes
            .into_iter()
            .flat_map(|node| {
                if node.kind() == "local_variable_declaration" {
                    self.declarations(node)
                } else {
                    vec![at("evaluate", node, vec![self.get(node)])]
                }
            })
            .collect()
    }

    fn switch_body(&self, node: Node) -> Vec<TreeNode> {
        code_children(required(node, "body"))
            .into_iter()
            .map(|part| {
                let (labels, rest): (Vec<Node>, Vec<Node>) = code_children(part)
                    .into_iter()
                    .partition(|child| child.kind() == "switch_label");
                let mut children: Vec<TreeNode> = labels
                    .into_iter()
                    .map(|label| grouped("label", label, self.each(label)))
                    .collect();
                let is_rule = part.kind() == "switch_rule";
                if is_rule {
                    children.extend(rest.into_iter().flat_map(|child| self.statements(child)));
                } else {
                    children.push(at("block", part, self.list(&rest)));
                }
                grouped(if is_rule { "rule" } else { "case" }, part, children)
            })
            .collect()
    }

    fn switch(&self, node: Node) -> TreeNode {
        let statement = node
            .parent()
            .is_some_and(|parent| matches!(parent.kind(), "block" | "expression_statement"));
        let mut children = vec![self.get(required(node, "condition"))];
        children.extend(self.switch_body(node));
        TreeNode {
            value: Some("switch".to_string()),
            ..at(if statement { "statement" } else { "expression" }, node, children)
        }
    }

    fn catch(&self, clause: Node) -> TreeNode {
        let parameter = present(
            code_children(clause)
                .into_iter()
                .find(|child| child.kind() == "catch_formal_parameter"),
        );
        let mut children: Vec<TreeNode> = code_children(parameter)
            .into_iter()
            .filter(|child| child.kind() == "catch_type")
            .map(|kind| self.type_node(Some(kind)))
            .collect();
        children.push(self.get(required(parameter, "name")));
        children.push(self.block_of(field(clause, "body")));
        grouped("catch", clause, children)
    }

    fn try_parts(&self, node: Node) -> Vec<TreeNode> {
        code_children(node)
            .into_iter()
            .filter_map(|child| match child.kind() {
                "catch_clause" => Some(self.catch(child)),
                "finally_clause" => Some(grouped(
                    "finally",
                    child,
                    vec![self.block_of(code_children(child).first().copied())],
                )),
                _ => None,
            })
            .collect()
    }

    fn resource(&self, resource: Node) -> TreeNode {
        match field(resource, "name") {
            None => at(
                "evaluate",
                resource,
                vec![self.get(present(code_children(resource).first().copied()))],
            ),
            Some(name) => at(
                "declare",
                resource,
                vec![
                    self.type_node(field(resource, "type")),
                    self.get(name),
                    self.get(required(resource, "value")),
                ],
            ),
        }
    }

    fn label_of(&self, kind: &'static str, node: Node) -> TreeNode {
        maybe_valued(
            kind,
            code_children(node).first().map(|label| self.text(*label).to_string()),
            node,
            Vec::new(),
        )
    }

    fn for_statement(&self, node: Node) -> TreeNode {
        let condition = field(node, "condition").map_or_else(none, |condition| self.get(condition));
        at(
            "for",
            node,
            vec![
                at("block", node, self.for_part(fields(node, "init"))),
                condition,
                at("block", node, self.for_part(fields(node, "update"))),
                self.block_of(field(node, "body")),
            ],
        )
    }

    fn try_with_resources(&self, node: Node) -> TreeNode {
        let mut children: Vec<TreeNode> = code_children(required(node, "resources"))
            .into_iter()
            .map(|resource| self.resource(resource))
            .collect();
        children.push(self.block_of(field(node, "body")));
        children.extend(self.try_parts(node));
        grouped("try", node, children)
    }

    fn explicit_constructor(&self, node: Node) -> TreeNode {
        let mut parts = vec![self.name(text(self.src, required(node, "constructor")), node)];
        parts.extend(self.each(required(node, "arguments")));
        at("evaluate", node, vec![at("call", node, parts)])
    }

    /// The conversion of a statement, or `None` for a kind the statement converters do not read.
    pub(super) fn statement(&self, node: Node) -> Option<Converted> {
        let one = |tree: TreeNode| Some(Converted::One(tree));
        match node.kind() {
            "block" | "constructor_body" => one(at("block", node, self.list(&code_children(node)))),
            "local_variable_declaration" => Some(Converted::Many(self.declarations(node))),
            "expression_statement" => one(at(
                "evaluate",
                node,
                vec![self.get(present(code_children(node).first().copied()))],
            )),
            "if_statement" => one(at(
                "if",
                node,
                vec![
                    self.get(required(node, "condition")),
                    self.block_of(field(node, "consequence")),
                    self.block_of(field(node, "alternative")),
                ],
            )),
            "return_statement" => one(at("return", node, vec![self.optional_child(node)])),
            "throw_statement" => one(at("throw", node, vec![self.optional_child(node)])),
            "break_statement" => one(self.label_of("break", node)),
            "continue_statement" => one(self.label_of("continue", node)),
            "for_statement" => one(self.for_statement(node)),
            "enhanced_for_statement" => one(at(
                "foreach",
                node,
                vec![
                    self.type_node(field(node, "type")),
                    self.get(required(node, "name")),
                    self.get(required(node, "value")),
                    self.block_of(field(node, "body")),
                ],
            )),
            "while_statement" => one(at(
                "while",
                node,
                vec![
                    self.get(required(node, "condition")),
                    self.block_of(field(node, "body")),
                ],
            )),
            "do_statement" => one(at(
                "do",
                node,
                vec![
                    self.block_of(field(node, "body")),
                    self.get(required(node, "condition")),
                ],
            )),
            "switch_expression" => one(self.switch(node)),
            "try_statement" => {
                let mut children = vec![self.block_of(field(node, "body"))];
                children.extend(self.try_parts(node));
                one(grouped("try", node, children))
            }
            "try_with_resources_statement" => one(self.try_with_resources(node)),
            "labeled_statement" => {
                let parts = code_children(node);
                let label = self.text(present(parts.first().copied()));
                one(grouped(
                    format!("label:{label}"),
                    node,
                    vec![self.block_of(parts.get(1).copied())],
                ))
            }
            "synchronized_statement" => one(grouped(
                "synchronized",
                node,
                vec![
                    self.get(present(code_children(node).first().copied())),
                    self.block_of(field(node, "body")),
                ],
            )),
            "assert_statement" => one(grouped("assert", node, self.each(node))),
            "yield_statement" => one(grouped("yield", node, vec![self.optional_child(node)])),
            "explicit_constructor_invocation" => one(self.explicit_constructor(node)),
            _ => None,
        }
    }
}
