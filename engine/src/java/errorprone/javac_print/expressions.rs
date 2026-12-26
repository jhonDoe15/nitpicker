//! Which form each kind of expression is printed in.
use super::literals::{character, integer, negated, negative, real};
use super::{Printer, is_annotation, parts};
use crate::engine::nodes::sitter::code_children;
use crate::java::types::expr::literal_text;
use tree_sitter::Node;

impl Printer<'_> {
    pub fn fallback(&self, node: Node, out: &mut String) {
        out.push_str(&self.collapsed(node));
    }

    pub fn expression(&self, node: Node, out: &mut String) {
        match node.kind() {
            "identifier" | "type_identifier" => self.name(node, out),
            "this"
            | "super"
            | "integral_type"
            | "floating_point_type"
            | "boolean_type"
            | "void_type"
            | "true"
            | "false"
            | "null_literal"
            | "new" => out.push_str(self.text(node)),
            "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
                out.push_str(&integer(self.text(node)));
            }
            "decimal_floating_point_literal" | "hex_floating_point_literal" => out.push_str(&real(self.text(node))),
            "character_literal" => out.push_str(&character(self.text(node))),
            "string_literal" => super::binary::string(&literal_text(self.file, node).unwrap_or_default(), out),
            "binary_expression" => self.binary(node, out),
            "assignment_expression" => self.around_operator(node, out),
            "marker_annotation" | "annotation" => self.annotation(node, out),
            "cast_expression" => self.cast(node, out),
            "instanceof_expression" => self.instance_test(node, out),
            "record_pattern" => self.record_pattern(node, out),
            "lambda_expression" if self.google.is_some() => self.google_lambda(node, out),
            "lambda_expression" => self.lambda(node, out),
            "class_literal" => self.class_literal(node, out),
            "array_type" => self.array_type(node, out),
            "wildcard" => self.wildcard(node, out),
            _ => self.compound(node, out),
        }
    }

    /// An expression that is its parts between fixed signs.
    fn compound(&self, node: Node, out: &mut String) {
        match node.kind() {
            "field_access"
            | "scoped_type_identifier"
            | "scoped_identifier"
            | "method_invocation"
            | "method_reference"
            | "generic_type" => self.dotted(node, out),
            "argument_list" => self.enclosed(node, ("(", ", ", ")"), out),
            "type_arguments" => self.enclosed(node, ("<", ", ", ">"), out),
            "array_initializer" | "element_value_array_initializer" => self.enclosed(node, ("{", ", ", "}"), out),
            "parenthesized_expression" => self.enclosed(node, ("(", "", ")"), out),
            "object_creation_expression" => self.creation(node, out),
            "array_creation_expression" => self.array_creation(node, out),
            "element_value_pair" => self.element(node, out),
            "array_access" => self.array_access(node, out),
            "unary_expression" if negative(node) => {
                let operand = node.child_by_field_name("operand");
                out.push_str(&negated(operand.map_or("", |operand| self.text(operand))));
            }
            "unary_expression" | "update_expression" => self.unary(node, out),
            "ternary_expression" => self.ternary(node, out),
            "explicit_constructor_invocation" => self.constructor_call(node, out),
            "annotated_type" => {
                for part in code_children(node) {
                    self.annotated_part(part, out);
                }
            }
            "switch_expression" => self.switch(node, out),
            _ => self.fallback(node, out),
        }
    }

    /// A name, after its qualifier where InlineMe gives it one.
    fn name(&self, node: Node, out: &mut String) {
        if let Some(qualifier) = self.google.and_then(|qualified| qualified.get(&node.id())) {
            out.push_str(qualifier);
            out.push('.');
        }
        out.push_str(self.text(node));
    }

    fn dotted(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            match part.kind() {
                "." | "::" => out.push_str(part.kind()),
                _ => self.expression(part, out),
            }
        }
    }

    fn enclosed(&self, node: Node, (open, separator, close): (&str, &str, &str), out: &mut String) {
        out.push_str(open);
        self.joined(&code_children(node), separator, out);
        out.push_str(close);
    }

    /// An annotation as written with a space after it, anything else as an expression.
    fn annotated_part(&self, part: Node, out: &mut String) {
        if is_annotation(part) {
            out.push_str(&self.collapsed(part));
            out.push(' ');
        } else {
            self.expression(part, out);
        }
    }

    fn creation(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            match part.kind() {
                "." => out.push('.'),
                "new" => out.push_str("new "),
                "class_body" => self.block(part, out),
                _ => self.annotated_part(part, out),
            }
        }
    }

    fn array_creation(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            match part.kind() {
                "new" => out.push_str("new "),
                "dimensions_expr" => self.sized_dimension(part, out),
                "dimensions" => self.dimensions(part, out),
                _ => self.annotated_part(part, out),
            }
        }
    }

    fn sized_dimension(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            match part.kind() {
                "[" | "]" => out.push_str(part.kind()),
                "marker_annotation" | "annotation" => {
                    out.push(' ');
                    self.annotated_part(part, out);
                }
                _ => self.expression(part, out),
            }
        }
    }

    fn element(&self, node: Node, out: &mut String) {
        if let (Some(key), Some(value)) = (node.child_by_field_name("key"), node.child_by_field_name("value")) {
            out.push_str(self.text(key));
            out.push_str(" = ");
            self.expression(value, out);
        }
    }

    fn array_access(&self, node: Node, out: &mut String) {
        let (Some(array), Some(index)) = (node.child_by_field_name("array"), node.child_by_field_name("index")) else {
            return self.fallback(node, out);
        };
        self.expression(array, out);
        out.push('[');
        self.expression(index, out);
        out.push(']');
    }

    fn unary(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            if part.is_named() {
                self.expression(part, out);
            } else {
                out.push_str(part.kind());
            }
        }
    }

    fn ternary(&self, node: Node, out: &mut String) {
        let field = |name| node.child_by_field_name(name);
        let (Some(condition), Some(yes), Some(no)) = (field("condition"), field("consequence"), field("alternative"))
        else {
            return self.fallback(node, out);
        };
        self.expression(condition, out);
        out.push_str(" ? ");
        self.expression(yes, out);
        out.push_str(" : ");
        self.expression(no, out);
    }

    fn constructor_call(&self, node: Node, out: &mut String) {
        if let Some(object) = node.child_by_field_name("object") {
            self.expression(object, out);
            out.push('.');
        }
        for field in ["type_arguments", "constructor", "arguments"] {
            if let Some(part) = node.child_by_field_name(field) {
                self.expression(part, out);
            }
        }
    }

    fn switch(&self, node: Node, out: &mut String) {
        out.push_str("switch ");
        if let Some(condition) = node.child_by_field_name("condition") {
            self.expression(condition, out);
        }
        out.push(' ');
        match node.child_by_field_name("body") {
            Some(body) => self.block(body, out),
            None => out.push_str("{\n}"),
        }
    }
}
