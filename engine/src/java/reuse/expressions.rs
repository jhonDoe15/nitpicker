//! The expression converters: port of `tree/expressions.mts`, one arm per node kind. Casts, instanceof, anonymous
//! class bodies and array creations keep the opaque shapes the TypeScript trees give them.
use super::context::Context;
use super::nodes::{
    annotated_rest, at, code_children, field, literal, maybe_valued, number_text, operator_of, present, required,
    valued,
};
use crate::near::units::{TreeNode, flat, none};
use tree_sitter::Node;

fn rest_of(name: TreeNode, node: Node) -> TreeNode {
    valued("expression", "rest", node, vec![name])
}

impl Context<'_> {
    /// A varargs parameter with an annotation before the ellipsis, which the grammar reads as an error.
    pub fn annotated_rest_parameter(&self, node: Node) -> Option<TreeNode> {
        let rest = annotated_rest(self.src, node)?;
        Some(at(
            "parameter",
            node,
            vec![
                self.type_node(Some(rest.kind)),
                rest_of(self.name(&rest.name, node), node),
            ],
        ))
    }

    fn operation(&self, kind: &'static str, node: Node) -> TreeNode {
        maybe_valued(
            kind,
            operator_of(node),
            node,
            vec![self.get(required(node, "left")), self.get(required(node, "right"))],
        )
    }

    fn arguments(&self, node: Node) -> Vec<TreeNode> {
        field(node, "arguments").map(|list| self.each(list)).unwrap_or_default()
    }

    fn invocation(&self, node: Node) -> TreeNode {
        let name = required(node, "name");
        let callee = match field(node, "object") {
            None => self.method(self.text(name), name),
            Some(object) => valued("member", self.text(name), node, vec![self.get(object)]),
        };
        let mut parts = vec![callee];
        parts.extend(self.arguments(node));
        at("call", node, parts)
    }

    fn creation(&self, node: Node) -> TreeNode {
        let mut parts = self.arguments(node);
        match code_children(node)
            .into_iter()
            .find(|child| child.kind() == "class_body")
        {
            Some(body) => {
                parts.push(self.opaque("expression", body));
                valued(
                    "expression",
                    format!("anonymous:{}", self.text(required(node, "type"))),
                    node,
                    parts,
                )
            }
            None => {
                parts.insert(0, self.type_node(field(node, "type")));
                at("new", node, parts)
            }
        }
    }

    fn update(&self, node: Node) -> TreeNode {
        let first = present(node.child(0));
        let prefix = matches!(first.kind(), "++" | "--");
        let operator = if prefix {
            first.kind()
        } else {
            present(node.child(node.child_count() - 1)).kind()
        };
        let value = format!("{}{operator}", if prefix { "prefix" } else { "postfix" });
        valued(
            "update",
            value,
            node,
            vec![self.get(present(code_children(node).first().copied()))],
        )
    }

    fn lambda_parameters(&self, node: Node) -> TreeNode {
        let parameters = required(node, "parameters");
        let list = if parameters.kind() == "identifier" {
            vec![parameters]
        } else {
            code_children(parameters)
        };
        let converted = list
            .into_iter()
            .map(|parameter| {
                if parameter.kind() == "identifier" {
                    at("parameter", parameter, vec![none(), self.get(parameter)])
                } else {
                    self.get(parameter)
                }
            })
            .collect();
        at("parameters", parameters, converted)
    }

    pub fn lambda_of(&self, node: Node) -> TreeNode {
        at(
            "lambda",
            node,
            vec![self.lambda_parameters(node), self.get(required(node, "body"))],
        )
    }

    fn instance_of(&self, node: Node) -> TreeNode {
        let target = match field(node, "pattern") {
            None => self.type_node(field(node, "right")),
            Some(pattern) => valued(
                "expression",
                format!("pattern:{}", flat(self.text(pattern))),
                pattern,
                Vec::new(),
            ),
        };
        let tested = match field(node, "name") {
            None => target,
            Some(name) => valued("expression", "binding", node, vec![target, self.get(name)]),
        };
        valued(
            "binary",
            "instanceof",
            node,
            vec![self.get(required(node, "left")), tested],
        )
    }

    fn spread_parameter(&self, node: Node) -> TreeNode {
        let parts: Vec<Node> = code_children(node)
            .into_iter()
            .filter(|child| child.kind() != "modifiers")
            .collect();
        let declarator = present(parts.get(1).copied());
        let name = if declarator.kind() == "variable_declarator" {
            field(declarator, "name")
        } else {
            Some(declarator)
        };
        at(
            "parameter",
            node,
            vec![
                self.type_node(parts.first().copied()),
                rest_of(self.get(present(name)), declarator),
            ],
        )
    }

    /// The tree node of an expression or parameter, or `None` for a kind the expression converters do not read.
    pub(super) fn expression(&self, node: Node) -> Option<TreeNode> {
        let text = self.text(node);
        Some(match node.kind() {
            "identifier" => self.name(text, node),
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal" => literal("number", number_text(text), node),
            "string_literal" => literal("string", text, node),
            "character_literal" => literal("char", text, node),
            "true" | "false" => literal("boolean", text, node),
            "null_literal" => literal("null", text, node),
            "this" => at("this", node, Vec::new()),
            "super" => self.name("super", node),
            "field_access" => {
                if let Some(qualified) = self.names.qualified_type(text) {
                    return Some(self.name(&qualified, node));
                }
                let name = self.text(required(node, "field"));
                TreeNode {
                    unstable: self.names.is_unstable(name).then_some(true),
                    ..valued("member", name, node, vec![self.get(required(node, "object"))])
                }
            }
            "method_invocation" => self.invocation(node),
            "object_creation_expression" => self.creation(node),
            "array_access" => at(
                "index",
                node,
                vec![self.get(required(node, "array")), self.get(required(node, "index"))],
            ),
            "binary_expression" => self.operation("binary", node),
            "unary_expression" => maybe_valued(
                "unary",
                operator_of(node),
                node,
                vec![self.get(required(node, "operand"))],
            ),
            "update_expression" => self.update(node),
            "assignment_expression" => self.operation("assign", node),
            "ternary_expression" => at(
                "conditional",
                node,
                vec![
                    self.get(required(node, "condition")),
                    self.get(required(node, "consequence")),
                    self.get(required(node, "alternative")),
                ],
            ),
            "lambda_expression" => self.lambda_of(node),
            "cast_expression" => valued(
                "expression",
                "cast",
                node,
                vec![self.type_node(field(node, "type")), self.get(required(node, "value"))],
            ),
            "instanceof_expression" => self.instance_of(node),
            "parenthesized_expression" | "dimensions_expr" => self.get(present(code_children(node).first().copied())),
            "array_initializer" => valued("expression", "array", node, self.each(node)),
            "array_creation_expression" => {
                let mut parts = vec![self.type_node(field(node, "type"))];
                parts.extend(code_children(node).into_iter().skip(1).map(|child| self.get(child)));
                valued("expression", "new-array", node, parts)
            }
            "class_literal" => valued(
                "expression",
                "class",
                node,
                vec![self.type_node(code_children(node).first().copied())],
            ),
            "formal_parameter" => at(
                "parameter",
                node,
                vec![self.type_node(field(node, "type")), self.get(required(node, "name"))],
            ),
            "spread_parameter" => self.spread_parameter(node),
            _ => return None,
        })
    }
}
