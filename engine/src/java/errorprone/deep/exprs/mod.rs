//! Expressions. javac's parser folds adjacent string literals of a `+` chain into one literal, and a `-` written
//! before a decimal integer literal into a negative literal.
use super::tree::{Build, token};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use tree_sitter::Node;

mod kinds;
mod patterns;
mod strings;

use kinds::{assignment_kind, binary_kind, literal_kind, update_kind};

pub fn operator(node: Node) -> Option<Node> {
    node.child_by_field_name("operator")
}

impl<'c, 't> Build<'c, 't> {
    pub fn select_dot(node: Node<'t>) -> Option<usize> {
        children(node)
            .into_iter()
            .rfind(|part| part.kind() == ".")
            .map(|part| part.start_byte())
    }

    /// javac's preferred position of an expression.
    pub fn pref(&self, node: Node<'t>) -> usize {
        let at = match node.kind() {
            "method_invocation" => node.child_by_field_name("arguments").map(|list| list.start_byte()),
            "field_access" | "class_literal" => Self::select_dot(node),
            "binary_expression" => match self.folded(node) {
                Some(operands) => operands.last().map(Self::operand_start),
                None => operator(node).map(|found| found.start_byte()),
            },
            "assignment_expression" | "update_expression" => operator(node)
                .or_else(|| {
                    children(node)
                        .into_iter()
                        .find(|part| matches!(part.kind(), "++" | "--"))
                })
                .map(|found| found.start_byte()),
            "unary_expression" => operator(node).map(|found| found.start_byte()),
            "array_access" => token(node, "["),
            "ternary_expression" => token(node, "?"),
            "instanceof_expression" => token(node, "instanceof"),
            "object_creation_expression" | "array_creation_expression" => token(node, "new"),
            _ => None,
        };
        at.unwrap_or(node.start_byte())
    }

    pub fn expr(&mut self, node: Node<'t>, level: usize) {
        if let Some(kind) = literal_kind(node, self.text(node)) {
            return self.start(node, level, kind);
        }
        match node.kind() {
            "identifier" | "this" | "super" | "type_identifier" => self.start(node, level, "IDENTIFIER"),
            "parenthesized_expression" => self.with_parts(node, level, "PARENTHESIZED"),
            "array_access" => self.with_parts(node, level, "ARRAY_ACCESS"),
            "update_expression" => self.with_parts(node, level, update_kind(node, self.text(node))),
            "field_access" => {
                self.start(node, level, "MEMBER_SELECT");
                self.qualified(node, level + 1);
            }
            "method_invocation" | "explicit_constructor_invocation" => self.invocation(node, level),
            "object_creation_expression" => self.creation(node, level),
            "array_creation_expression" => self.new_array(node, level),
            "array_initializer" => {
                self.push(level, "NEW_ARRAY", Some(node.start_byte()), Some(node));
                self.null(level + 1);
                self.parts(node, level + 1);
            }
            "cast_expression" => self.cast(node, level),
            "binary_expression" => self.binary(node, level),
            "assignment_expression" => {
                self.start(node, level, assignment_kind(self.operator_text(node)));
                self.sides(node, &["left", "right"], level + 1);
            }
            "unary_expression" => self.unary(node, level),
            "ternary_expression" => {
                self.start(node, level, "CONDITIONAL_EXPRESSION");
                self.sides(node, &["condition", "consequence", "alternative"], level + 1);
            }
            "instanceof_expression" => self.instance_of(node, level),
            "lambda_expression" => self.lambda(node, level),
            "method_reference" => self.reference(node, level),
            "class_literal" => {
                self.start(node, level, "MEMBER_SELECT");
                if let Some(written) = code_children(node).into_iter().next() {
                    self.ty(written, level + 1);
                }
            }
            "switch_expression" => self.switch(node, level, "SWITCH_EXPRESSION"),
            _ if Self::is_type(node) => self.ty(node, level),
            _ => self.give_up(line!()),
        }
    }

    /// Adds the node of an expression at its preferred position.
    fn start(&mut self, node: Node<'t>, level: usize, kind: &'static str) {
        self.push(level, kind, Some(self.pref(node)), Some(node));
    }

    fn with_parts(&mut self, node: Node<'t>, level: usize, kind: &'static str) {
        self.start(node, level, kind);
        self.parts(node, level + 1);
    }

    /// Adds every part of a node as an expression.
    fn parts(&mut self, node: Node<'t>, level: usize) {
        for part in code_children(node) {
            self.expr(part, level);
        }
    }

    fn sides(&mut self, node: Node<'t>, names: &[&str], level: usize) {
        for name in names {
            if let Some(part) = node.child_by_field_name(name) {
                self.expr(part, level);
            }
        }
    }

    fn operator_text(&self, node: Node) -> &'c str {
        operator(node).map_or("", |found| self.text(found))
    }

    fn cast(&mut self, node: Node<'t>, level: usize) {
        self.start(node, level, "TYPE_CAST");
        let mut cursor = node.walk();
        let types: Vec<Node<'t>> = node.children_by_field_name("type", &mut cursor).collect();
        let is_intersection = types.len() > 1;
        if is_intersection {
            self.push(level + 1, "INTERSECTION_TYPE", Some(self.pref(node)), None);
        }
        for one in types {
            self.ty(one, level + if is_intersection { 2 } else { 1 });
        }
        self.sides(node, &["value"], level + 1);
    }

    fn binary(&mut self, node: Node<'t>, level: usize) {
        if let Some(operands) = self.folded(node) {
            return self.chain(&operands, level);
        }
        self.start(node, level, binary_kind(self.operator_text(node)));
        self.sides(node, &["left", "right"], level + 1);
    }

    fn unary(&mut self, node: Node<'t>, level: usize) {
        if self.negative_literal(node).is_some() {
            let long = self.text(node).ends_with(['l', 'L']);
            return self.start(node, level, if long { "LONG_LITERAL" } else { "INT_LITERAL" });
        }
        let kind = match self.operator_text(node) {
            "-" => "UNARY_MINUS",
            "+" => "UNARY_PLUS",
            "!" => "LOGICAL_COMPLEMENT",
            _ => "BITWISE_COMPLEMENT",
        };
        self.start(node, level, kind);
        self.sides(node, &["operand"], level + 1);
    }

    fn reference(&mut self, node: Node<'t>, level: usize) {
        self.push(level, "MEMBER_REFERENCE", Some(node.start_byte()), Some(node));
        for part in code_children(node) {
            match part.kind() {
                "type_arguments" => {
                    for argument in code_children(part) {
                        self.ty(argument, level + 1);
                    }
                }
                "identifier" if part.start_byte() > node.start_byte() => {}
                _ => self.qualifier(part, level + 1),
            }
        }
    }

    /// A name before `::`: a type or an expression.
    pub fn qualifier(&mut self, part: Node<'t>, level: usize) {
        if Self::is_type(part) {
            self.ty(part, level);
        } else {
            self.expr(part, level);
        }
    }

    /// The selected part of a field access or a call: `Outer.super.x` selects from `Outer.super`.
    pub fn qualified(&mut self, node: Node<'t>, level: usize) {
        let Some(object) = node.child_by_field_name("object") else {
            return;
        };
        let constructor = node.child_by_field_name("constructor");
        let outer_super = children(node)
            .into_iter()
            .find(|part| part.kind() == "super" && *part != object && Some(*part) != constructor);
        match outer_super {
            Some(_) => {
                let first = children(node)
                    .into_iter()
                    .find(|part| part.kind() == ".")
                    .map(|part| part.start_byte());
                self.push(level, "MEMBER_SELECT", first, None);
                self.expr(object, level + 1);
            }
            None => self.expr(object, level),
        }
    }

    pub fn invocation(&mut self, node: Node<'t>, level: usize) {
        let open = node.child_by_field_name("arguments").map(|list| list.start_byte());
        self.push(level, "METHOD_INVOCATION", open, Some(node));
        if let Some(arguments) = node.child_by_field_name("type_arguments") {
            for argument in code_children(arguments) {
                self.ty(argument, level + 1);
            }
        }
        let name = node
            .child_by_field_name("name")
            .or_else(|| node.child_by_field_name("constructor"));
        if node.child_by_field_name("object").is_some() {
            let dot = name.and_then(|name| {
                children(node)
                    .into_iter()
                    .rfind(|part| part.kind() == "." && part.start_byte() < name.start_byte())
            });
            self.push(level + 1, "MEMBER_SELECT", dot.map(|dot| dot.start_byte()), None);
            self.qualified(node, level + 2);
        } else {
            let constructor = node.kind() == "explicit_constructor_invocation";
            let at = node
                .child_by_field_name("type_arguments")
                .filter(|_| constructor)
                .or(name)
                .map(|found| found.start_byte());
            self.push(level + 1, "IDENTIFIER", at, name);
        }
        for argument in node.child_by_field_name("arguments").map_or_default(code_children) {
            self.expr(argument, level + 1);
        }
    }

    pub fn creation(&mut self, node: Node<'t>, level: usize) {
        self.push(level, "NEW_CLASS", token(node, "new"), Some(node));
        let inner = level + 1;
        let skipped = ["type", "arguments", "type_arguments"];
        let enclosing = code_children(node).into_iter().find(|part| {
            !skipped
                .iter()
                .any(|field| node.child_by_field_name(field) == Some(*part))
                && !matches!(part.kind(), "class_body" | "annotation" | "marker_annotation")
        });
        match enclosing {
            Some(outer) => self.expr(outer, inner),
            None => self.null(inner),
        }
        if let Some(written) = node.child_by_field_name("type") {
            self.created(node, written, inner);
        }
        if let Some(arguments) = node.child_by_field_name("type_arguments") {
            for argument in code_children(arguments) {
                self.ty(argument, inner);
            }
        }
        for argument in node.child_by_field_name("arguments").map_or_default(code_children) {
            self.expr(argument, inner);
        }
        match code_children(node).into_iter().find(|part| part.kind() == "class_body") {
            Some(body) if enclosing.is_some() => {
                self.give_up(line!());
                self.anonymous(node, body, inner, "CLASS", None);
            }
            Some(body) => self.anonymous(node, body, inner, "CLASS", None),
            None => self.null(inner),
        }
    }
}
