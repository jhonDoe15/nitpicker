//! The parameters of methods, constructors and lambdas, and the components of records.
use super::super::{Builder, Marks, count, find, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use tree_sitter::Node;

/// The parameters in a list, without the receiver parameter.
pub fn formals(parameters: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    code_children(parameters)
        .into_iter()
        .filter(|kid| matches!(kid.kind(), "formal_parameter" | "spread_parameter"))
}

/// The type of a parameter; that of a varargs one is without its dots.
pub fn written_type(parameter: Node<'_>) -> Option<Node<'_>> {
    if parameter.kind() != "spread_parameter" {
        return parameter.field("type");
    }
    code_children(parameter)
        .into_iter()
        .find(|part| !matches!(part.kind(), "modifiers" | "variable_declarator"))
}

fn is_varargs(parameter: Node) -> bool {
    parameter.kind() == "spread_parameter"
}

impl<'t> Builder<'_, 't> {
    /// Adds the parameters; returns how many there are and whether one is varargs.
    pub fn formal_parameters(&mut self, parent: u32, node: Node<'t>) -> (usize, bool) {
        let id = self.at(parent, "FormalParameters", node);
        for kid in code_children(node) {
            match kid.kind() {
                "formal_parameter" | "spread_parameter" => {
                    let parameter = self.at(id, "FormalParameter", kid);
                    self.parameter_parts(parameter, kid, "local");
                    self.set(parameter, "Varargs", flag(is_varargs(kid)));
                }
                "receiver_parameter" => {
                    let receiver = self.at(id, "ReceiverParameter", kid);
                    let is_type = |part: &Node| part.kind().ends_with("type") || part.kind() == "type_identifier";
                    if let Some(written) = code_children(kid).into_iter().find(is_type) {
                        self.ty(receiver, written);
                    }
                }
                _ => {}
            }
        }
        let arity = formals(node).count();
        self.set(id, "Size", count(arity));
        (arity, formals(node).any(is_varargs))
    }

    pub fn record_components(&mut self, parent: u32, node: Node<'t>) {
        let parts = code_children(node);
        let id = if let (Some(first), Some(last)) = (parts.first(), parts.last()) {
            let (start, end) = (first.start_byte(), last.end_byte());
            self.open(parent, "RecordComponentList", Some(node), start, end)
        } else {
            let close = find(node, ")").map_or(node.end_byte(), |close| close.start_byte());
            self.open(parent, "RecordComponentList", Some(node), close, close)
        };
        for kid in &parts {
            let component = self.at(id, "RecordComponent", *kid);
            self.parameter_parts(component, *kid, "private");
            self.set(component, "Varargs", flag(is_varargs(*kid)));
        }
        self.set_size(id);
        self.set(id, "Varargs", flag(parts.last().is_some_and(|last| is_varargs(*last))));
    }

    /// Modifier list, type and variable id of a parameter-like declaration.
    pub fn parameter_parts(&mut self, id: u32, node: Node<'t>, visibility: &'static str) {
        let is_component = self.node(id).name == "RecordComponent";
        let implicit: &[&'static str] = if is_component { &["private", "final"] } else { &[] };
        let effective = self.modifiers(id, node, implicit);
        let is_final = effective.contains(&"final");
        if let Some(written) = written_type(node).filter(|written| self.text(*written) != "var") {
            if is_varargs(node) {
                self.varargs_type(id, node, written);
            } else {
                self.ty(id, written);
            }
        }
        let declarator = find(node, "variable_declarator");
        let name = declarator
            .and_then(|declarator| declarator.field("name"))
            .or_else(|| node.field("name"));
        if let Some(name) = name {
            let dimensions = declarator.unwrap_or(node).field("dimensions");
            let variable = self.variable(id, name, dimensions, Marks::local(visibility, is_final));
            if let Some(dimensions) = dimensions {
                self.dimensions(variable, dimensions);
            }
        }
        self.set(id, "Visibility", text(visibility));
        if !is_component {
            self.set(id, "Final", flag(is_final));
        }
    }

    /// The array type of a varargs parameter, `written` with the dots after it as its last dimension.
    fn varargs_type(&mut self, parent: u32, node: Node<'t>, written: Node<'t>) {
        let dots = find(node, "...");
        let end = dots.unwrap_or(written).end_byte();
        let id = self.open(parent, "ArrayType", Some(node), written.start_byte(), end);
        let is_array = written.kind() == "array_type";
        let element = written.field("element").filter(|_| is_array).unwrap_or(written);
        let inner = written.field("dimensions").filter(|_| is_array);
        self.ty(id, element);
        let start = inner.or(dots).map_or(end, |first| first.start_byte());
        let dimensions = self.open(id, "ArrayDimensions", None, start, end);
        if let Some(inner) = inner {
            self.add_dimensions(dimensions, inner);
        }
        if let Some(dots) = dots {
            let last = self.at(dimensions, "ArrayTypeDim", dots);
            self.set(last, "Varargs", flag(true));
            let annotated = self.hidden_annotation(last, inner.unwrap_or(element).end_byte());
            if let Some(start) = annotated.filter(|_| inner.is_none()) {
                self.node(dimensions).start = start;
            }
        }
        self.set_size(dimensions);
        let depth = self.node(dimensions).children.len();
        self.set(id, "ArrayDepth", count(depth));
    }

    /// An annotation before the dots of a varargs parameter is hidden from the grammar; it is read from the text
    /// between `from` and the dots, and returned is where it starts.
    fn hidden_annotation(&mut self, dots: u32, from: usize) -> Option<usize> {
        let between = &self.file.text[from..self.node(dots).start];
        let at = between.find('@')?;
        let name = between[at + 1..].trim();
        let is_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$');
        if name.is_empty() || !name.chars().all(is_name) {
            return None;
        }
        let (start, end) = (from + at, from + at + 1 + name.len());
        self.node(dots).start = start;
        let id = self.open(dots, "Annotation", None, start, end);
        let simple = name.rsplit('.').next().unwrap_or(name);
        self.set(id, "SimpleName", text(simple));
        let written = self.open(id, "ClassType", None, start + 1, end);
        self.set(written, "SimpleName", text(simple));
        self.set(written, "FullyQualified", flag(name.contains('.')));
        Some(start)
    }
}
