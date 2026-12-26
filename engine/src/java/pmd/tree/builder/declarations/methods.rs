//! Methods and constructors.
use super::super::modifiers::visibility;
use super::super::{Builder, count, find, flag, is_annotation, range, text};
use super::Owner;
use super::parameters::formals;
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use tree_sitter::Node;

/// The modifiers a method of an interface has without writing them.
fn implied(node: Node) -> Vec<&'static str> {
    let modifiers = find(node, "modifiers");
    let writes = |modifier: &str| modifiers.is_some_and(|written| find(written, modifier).is_some());
    if writes("private") {
        return Vec::new();
    }
    let mut implied = vec!["public"];
    if node.field("body").is_none() && !writes("static") && !writes("default") {
        implied.push("abstract");
    }
    implied
}

impl<'t> Builder<'_, 't> {
    pub fn method(&mut self, parent: u32, node: Node<'t>, owner: Owner) {
        let id = self.at(parent, "MethodDeclaration", node);
        let implicit = if owner.is_interface() {
            implied(node)
        } else {
            Vec::new()
        };
        let effective = self.modifiers(id, node, &implicit);
        self.type_parameters(id, node);
        if let Some(result) = node.field("type") {
            self.result(id, node, result);
        }
        let (arity, is_varargs) = match node.field("parameters") {
            Some(parameters) => self.formal_parameters(id, parameters),
            None => self.no_parameters(id, node),
        };
        self.throws(id, node);
        if let Some(value) = node.field("value") {
            let default = self.at(id, "DefaultValue", value);
            if let Some(keyword) = find(node, "default") {
                self.node(default).start = keyword.start_byte();
            }
            self.member_value(default, value);
        }
        if let Some(body) = node.field("body") {
            self.block(id, body);
        }
        self.node(id).report = node.field("name").map(range);
        let name = node.field("name").map_or_default(|name| self.text(name));
        self.set(id, "Name", text(name));
        self.set(id, "Arity", count(arity));
        self.set_flags(
            id,
            &[
                ("Varargs", is_varargs),
                ("Void", is_void(node)),
                ("Abstract", effective.contains(&"abstract")),
                ("Static", effective.contains(&"static")),
                ("Final", effective.contains(&"final")),
                (
                    "Overridden",
                    self.says_override(node) || self.overrides(node, name, arity),
                ),
                (
                    "MainMethod",
                    name == "main" && is_void(node) && self.starts_program(node, &effective, arity),
                ),
            ],
        );
        self.set(id, "Visibility", text(visibility(&effective)));
    }

    /// The type a method returns; annotations between the type parameters and the type belong to the type.
    fn result(&mut self, method: u32, node: Node<'t>, result: Node<'t>) {
        let written = self.ty(method, result);
        let mut loose = code_children(node);
        loose.retain(|part| is_annotation(*part) && part.end_byte() <= result.start_byte());
        self.annotate(written, &loose);
    }

    /// The empty parameter list of an element of an annotation type.
    fn no_parameters(&mut self, method: u32, node: Node<'t>) -> (usize, bool) {
        let at = node.field("name").unwrap_or(node).end_byte();
        let start = find(node, "(").map_or(at, |open| open.start_byte());
        let end = find(node, ")").map_or(at, |close| close.end_byte());
        let id = self.open(method, "FormalParameters", None, start, end);
        self.set(id, "Size", count(0));
        (0, false)
    }

    fn throws(&mut self, method: u32, node: Node<'t>) {
        if let Some(throws) = find(node, "throws") {
            self.type_list(method, "ThrowsList", throws, throws);
        }
    }

    fn says_override(&self, method: Node) -> bool {
        let written = find(method, "modifiers").map_or_default(code_children);
        written.into_iter().filter(|part| is_annotation(*part)).any(|part| {
            let written = self.joined(part);
            let name = written.trim_start_matches('@').trim_end_matches("()");
            matches!(name, "Override" | "java.lang.Override")
        })
    }

    /// Whether a `void main` is one that Java starts.
    fn starts_program(&self, method: Node, effective: &[&str], arity: usize) -> bool {
        let takes_strings = || {
            let parameters = method.field("parameters");
            arity == 1 && parameters.is_some_and(|parameters| self.takes_string_array(parameters))
        };
        if effective.contains(&"public") && effective.contains(&"static") && takes_strings() {
            return true;
        }
        self.compact && !effective.contains(&"private") && (arity == 0 || takes_strings())
    }

    /// Whether the one parameter of a method is a `String[]`, written as an array or as varargs, as `main` takes it.
    fn takes_string_array(&self, parameters: Node) -> bool {
        let Some(parameter) = formals(parameters).next() else {
            return false;
        };
        let written = |node: Node| self.joined(node);
        let string = |name: &str| name == "String" || name == "java.lang.String";
        if parameter.kind() == "spread_parameter" {
            return code_children(parameter)
                .into_iter()
                .any(|kid| kid.kind().ends_with("type_identifier") && string(&written(kid)));
        }
        let kind = parameter.field("type").map_or_default(written);
        let dimensions = parameter.field("dimensions").map_or_default(written);
        match kind.strip_suffix("[]") {
            Some(element) => string(element) && dimensions.is_empty(),
            None => string(&kind) && dimensions == "[]",
        }
    }

    pub fn constructor(&mut self, parent: u32, node: Node<'t>, owner: Owner) {
        let id = self.at(parent, "ConstructorDeclaration", node);
        let effective = self.modifiers(id, node, implied_of_constructor(owner));
        self.type_parameters(id, node);
        let parameters = node.field("parameters");
        let (arity, is_varargs) = parameters.map_or((0, false), |parameters| self.formal_parameters(id, parameters));
        self.throws(id, node);
        self.constructor_body(id, node);
        self.set(
            id,
            "Name",
            text(node.field("name").map_or_default(|name| self.text(name))),
        );
        self.set(id, "Abstract", flag(false));
        self.set(id, "Static", flag(false));
        self.set(id, "Arity", count(arity));
        self.set(id, "Varargs", flag(is_varargs));
        self.set(id, "Visibility", text(visibility(&effective)));
    }

    /// The constructor of a record that leaves its parameters out.
    pub fn compact_constructor(&mut self, parent: u32, node: Node<'t>, owner: Owner) {
        let id = self.at(parent, "CompactConstructorDeclaration", node);
        let effective = self.modifiers(id, node, implied_of_constructor(owner));
        self.constructor_body(id, node);
        self.set(id, "Visibility", text(visibility(&effective)));
    }

    fn constructor_body(&mut self, id: u32, node: Node<'t>) {
        if let Some(body) = node.field("body") {
            self.block(id, body);
        }
        let name = node.field("name");
        self.node(id).report = name.map(range);
        self.set(id, "Image", text(name.map_or_default(|name| self.text(name))));
    }
}

fn is_void(method: Node) -> bool {
    method.field("type").is_some_and(|result| result.kind() == "void_type")
}

fn implied_of_constructor(owner: Owner) -> &'static [&'static str] {
    if owner == Owner::Enum { &["private"] } else { &[] }
}
