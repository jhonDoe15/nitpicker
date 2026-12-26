//! Types, annotations and patterns.
use super::{Printer, is_annotation, parts};
use crate::engine::nodes::sitter::code_children;
use tree_sitter::Node;

impl Printer<'_> {
    pub fn annotation(&self, node: Node, out: &mut String) {
        out.push('@');
        if let Some(name) = node.child_by_field_name("name") {
            self.expression(name, out);
        }
        let arguments = node.child_by_field_name("arguments").map_or_default(code_children);
        if !arguments.is_empty() {
            out.push('(');
            self.joined(&arguments, ", ", out);
            out.push(')');
        }
    }

    pub fn class_literal(&self, node: Node, out: &mut String) {
        let written = code_children(node).into_iter().filter(|part| !is_annotation(*part));
        self.joined(&written.collect::<Vec<_>>(), "", out);
        out.push_str(".class");
    }

    pub fn array_type(&self, node: Node, out: &mut String) {
        if let Some(element) = node.child_by_field_name("element") {
            self.expression(element, out);
        }
        if let Some(dimensions) = node.child_by_field_name("dimensions") {
            self.dimensions(dimensions, out);
        }
    }

    pub fn wildcard(&self, node: Node, out: &mut String) {
        out.push('?');
        let is_lower = parts(node).iter().any(|part| part.kind() == "super");
        let mut written = code_children(node).into_iter();
        if let Some(bound) = written.rfind(|part| !is_annotation(*part) && part.kind() != "super") {
            out.push_str(if is_lower { " super " } else { " extends " });
            self.expression(bound, out);
        }
    }

    pub fn cast(&self, node: Node, out: &mut String) {
        let value = node.child_by_field_name("value");
        let mut kinds = code_children(node);
        kinds.retain(|part| Some(*part) != value);
        out.push('(');
        self.joined(&kinds, " & ", out);
        out.push(')');
        if self.google.is_some() {
            out.push(' ');
        }
        if let Some(value) = value {
            self.expression(value, out);
        }
    }

    pub fn instance_test(&self, node: Node, out: &mut String) {
        for part in parts(node) {
            match part.kind() {
                "instanceof" => out.push_str(" instanceof "),
                "final" => out.push_str("final "),
                _ if node.child_by_field_name("name") == Some(part) => {
                    out.push(' ');
                    out.push_str(self.text(part));
                }
                _ => self.expression(part, out),
            }
        }
    }

    pub fn record_pattern(&self, node: Node, out: &mut String) {
        let parts = parts(node);
        if let Some(kind) = parts.first() {
            self.expression(*kind, out);
        }
        out.push('(');
        let bodies = parts.into_iter().filter(|part| part.kind() == "record_pattern_body");
        for (at, component) in bodies.flat_map(code_children).enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            self.component(component, out);
        }
        out.push(')');
    }

    fn component(&self, component: Node, out: &mut String) {
        if component.kind() == "record_pattern" {
            return self.record_pattern(component, out);
        }
        match code_children(component).as_slice() {
            [kind, name] if self.text(*kind) == "var" => {
                out.push_str("/*missing*/ ");
                out.push_str(self.text(*name));
            }
            [kind, name] => {
                self.expression(*kind, out);
                out.push(' ');
                out.push_str(self.text(*name));
            }
            [only] if only.kind() == "record_pattern" => self.record_pattern(*only, out),
            _ => out.push_str(&self.collapsed(component)),
        }
    }
}
