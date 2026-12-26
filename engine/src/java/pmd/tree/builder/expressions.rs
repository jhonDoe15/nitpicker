//! Expressions.
mod access;
mod creation;
mod lambdas;
mod literals;
mod operators;

use super::{Builder, count, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use crate::java::pmd::tree::Value;
use access::access_type;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn expr(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let mut inner = node;
        let mut depth = 0;
        while inner.kind() == "parenthesized_expression" {
            let Some(next) = code_children(inner).first().copied() else {
                break;
            };
            inner = next;
            depth += 1;
        }
        let id = self.plain(parent, inner);
        if self.node(id).name != "AmbiguousName" {
            self.set(id, "Parenthesized", flag(depth > 0));
            self.set(id, "ParenthesisDepth", Value::Whole(depth));
            if depth > 0 {
                self.node(id).start = node.start_byte();
                self.node(id).end = node.end_byte();
            }
            if self.get(id, "CompileTimeConstant").is_none() {
                let constant = self.constant(id);
                self.set(id, "CompileTimeConstant", flag(constant));
            }
        }
        id
    }

    /// An expression without the parentheses around it.
    fn plain(&mut self, parent: u32, node: Node<'t>) -> u32 {
        if let Some(id) = self.literal(parent, node) {
            return id;
        }
        match node.kind() {
            "identifier" => {
                let id = self.at(parent, "VariableAccess", node);
                self.name_access(id, node, node)
            }
            "this" => self.at(parent, "ThisExpression", node),
            "super" => self.at(parent, "SuperExpression", node),
            "field_access" | "scoped_identifier" => self.field_access(parent, node),
            "method_invocation" => self.method_call(parent, node),
            "object_creation_expression" => self.constructor_call(parent, node),
            "array_creation_expression" => self.array_creation(parent, node),
            "array_initializer" => {
                let id = self.at(parent, "ArrayInitializer", node);
                let values = code_children(node);
                for value in &values {
                    self.expr(id, *value);
                }
                self.set(id, "Length", count(values.len()));
                id
            }
            "array_access" => {
                let id = self.at(parent, "ArrayAccess", node);
                self.exprs_in(id, node, &["array", "index"]);
                self.set(id, "AccessType", text(access_type(node)));
                id
            }
            "binary_expression" => self.binary(parent, node),
            "instanceof_expression" => self.instance_of(parent, node),
            "unary_expression" | "update_expression" => self.unary(parent, node),
            "assignment_expression" => self.assignment(parent, node),
            "ternary_expression" => {
                let id = self.at(parent, "ConditionalExpression", node);
                self.exprs_in(id, node, &["condition", "consequence", "alternative"]);
                id
            }
            "cast_expression" => self.cast(parent, node),
            "lambda_expression" => self.lambda(parent, node),
            "method_reference" => self.method_reference(parent, node),
            "class_literal" => {
                let id = self.at(parent, "ClassLiteral", node);
                if let Some(written) = code_children(node).first() {
                    self.ty(id, *written);
                }
                id
            }
            "switch_expression" => self.switch(parent, node, "SwitchExpression"),
            _ => self.at(parent, "UnknownExpression", node),
        }
    }

    /// The expressions in the named fields of a node that it has.
    fn exprs_in(&mut self, parent: u32, node: Node<'t>, fields: &[&'static str]) {
        for part in fields.iter().filter_map(|field| node.field(field)) {
            self.expr(parent, part);
        }
    }

    /// Marks a node that stands where an expression does and has no value of its own.
    fn set_no_constant(&mut self, id: u32) {
        self.set(id, "CompileTimeConstant", flag(false));
        self.set(id, "Parenthesized", flag(false));
    }

    /// Whether an operator expression is made of compile-time constants only.
    fn constant(&self, id: u32) -> bool {
        let node = &self.nodes[id as usize];
        let all = |from: usize| {
            node.children[from..]
                .iter()
                .all(|child| self.is(*child, "CompileTimeConstant"))
        };
        match node.name {
            "InfixExpression" => {
                !matches!(self.get(id, "Operator"), Some(Value::Text(sign)) if &**sign == "instanceof") && all(0)
            }
            "UnaryExpression" => {
                !matches!(self.get(id, "Operator"), Some(Value::Text(sign)) if &**sign == "++" || &**sign == "--")
                    && all(0)
            }
            "ConditionalExpression" | "ArrayInitializer" => all(0),
            "CastExpression" => {
                let simple = node.children.first().is_some_and(|written| {
                    let written = &self.nodes[*written as usize];
                    written.name == "PrimitiveType"
                        || written.attributes.iter().any(|(key, value)| {
                            *key == "SimpleName" && matches!(value, Value::Text(name) if &**name == "String")
                        })
                });
                simple && all(1)
            }
            "VariableAccess" | "FieldAccess" => node.source.is_some_and(|source| self.resolver.constant_field(source)),
            _ => false,
        }
    }

    /// The arguments of a call; returns how many there are.
    pub fn arguments(&mut self, parent: u32, node: Node<'t>) -> usize {
        let id = self.at(parent, "ArgumentList", node);
        for kid in code_children(node) {
            self.expr(id, kid);
        }
        self.set_size(id);
        self.nodes[id as usize].children.len()
    }
}
