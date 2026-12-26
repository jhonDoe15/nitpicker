//! Lambdas with their parameters, as javac and as InlineMe's `GooglePrinter` print them.
use super::{Printer, is_annotation, parts};
use crate::engine::nodes::sitter::code_children;
use tree_sitter::Node;

/// The declared type of a lambda parameter, of a variable arity one too.
fn declared_type(parameter: Node) -> Option<Node> {
    parameter.child_by_field_name("type").or_else(|| {
        code_children(parameter)
            .into_iter()
            .find(|part| !matches!(part.kind(), "modifiers" | "variable_declarator"))
    })
}

fn declarator(parameter: Node) -> Option<Node> {
    let mut parts = code_children(parameter).into_iter();
    parts.find(|part| part.kind() == "variable_declarator")
}

fn name(parameter: Node) -> Option<Node> {
    let own = parameter.child_by_field_name("name");
    own.or_else(|| declarator(parameter)?.child_by_field_name("name"))
}

impl Printer<'_> {
    pub fn lambda_parameters(&self, node: Node, out: &mut String) {
        match node.kind() {
            "identifier" => {
                out.push('(');
                out.push_str(self.text(node));
                out.push(')');
            }
            "inferred_parameters" => {
                out.push('(');
                self.joined(&code_children(node), ",", out);
                out.push(')');
            }
            _ => {
                out.push('(');
                for (at, parameter) in code_children(node).into_iter().enumerate() {
                    if at > 0 {
                        out.push_str(", ");
                    }
                    self.parameter(parameter, out);
                }
                out.push(')');
            }
        }
    }

    pub fn lambda(&self, node: Node, out: &mut String) {
        if let Some(parameters) = node.child_by_field_name("parameters") {
            self.lambda_parameters(parameters, out);
        }
        out.push_str("->");
        self.lambda_body(node, out);
    }

    fn lambda_body(&self, node: Node, out: &mut String) {
        match node.child_by_field_name("body") {
            Some(body) if body.kind() == "block" => self.block(body, out),
            Some(body) => self.expression(body, out),
            None => {}
        }
    }

    /// `GooglePrinter.visitLambda`: explicit parameters printed in parentheses, implicit ones by name, in
    /// parentheses unless there is exactly one, then ` -> ` and the body.
    pub fn google_lambda(&self, node: Node, out: &mut String) {
        let parameters = node.child_by_field_name("parameters");
        let is_explicit = parameters.is_some_and(|list| self.tells_types(list));
        let listed: Vec<Node> = match parameters {
            Some(list) if list.kind() == "identifier" => vec![list],
            Some(list) => code_children(list),
            None => Vec::new(),
        };
        let has_parentheses = listed.len() != 1 || is_explicit;
        if has_parentheses {
            out.push('(');
        }
        for (at, parameter) in listed.iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            match name(*parameter) {
                Some(name) if is_explicit => self.google_parameter(*parameter, name, out),
                name => out.push_str(self.text(name.unwrap_or(*parameter))),
            }
        }
        if has_parentheses {
            out.push(')');
        }
        out.push_str(" -> ");
        self.lambda_body(node, out);
    }

    fn tells_types(&self, list: Node) -> bool {
        let first = code_children(list).first().copied().and_then(declared_type);
        list.kind() == "formal_parameters" && first.is_some_and(|kind| self.text(kind) != "var")
    }

    fn google_parameter(&self, parameter: Node, name: Node, out: &mut String) {
        let own = code_children(parameter);
        if let Some(holder) = own.iter().find(|part| part.kind() == "modifiers") {
            self.modifiers(*holder, out);
        }
        if let Some(kind) = declared_type(parameter) {
            self.expression(kind, out);
        }
        let declarators = own.iter().filter(|part| part.kind() == "variable_declarator");
        let inner: Vec<Node> = declarators.flat_map(|part| code_children(*part)).collect();
        for dimensions in own.iter().chain(&inner).filter(|part| part.kind() == "dimensions") {
            self.dimensions(*dimensions, out);
        }
        let is_spread = parameter.kind() == "spread_parameter";
        out.push_str(if is_spread { "... " } else { " " });
        out.push_str(self.text(name));
    }

    fn modifiers(&self, holder: Node, out: &mut String) {
        for modifier in parts(holder) {
            if is_annotation(modifier) {
                out.push_str(&self.collapsed(modifier));
                out.push('\n');
            } else {
                out.push_str(modifier.kind());
                out.push(' ');
            }
        }
    }

    fn parameter(&self, parameter: Node, out: &mut String) {
        let kind = parameter.child_by_field_name("type");
        let name = parameter.child_by_field_name("name");
        let inferred = kind.is_some_and(|kind| self.text(kind) == "var");
        for part in parts(parameter) {
            match part.kind() {
                "modifiers" => self.modifiers(part, out),
                _ if Some(part) == kind => {
                    if !inferred {
                        self.expression(part, out);
                        out.push(' ');
                    }
                }
                _ if Some(part) == name => out.push_str(self.text(part)),
                "dimensions" => self.dimensions(part, out),
                _ => {}
            }
        }
    }
}
