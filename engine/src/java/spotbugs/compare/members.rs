//! The members of a class as the comparison walk enters them: each method on its own, its parameters first.
use super::values::{Frame, Walk};
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

const CLASSES: &[&str] = &[
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
    "local_class_declaration",
];

/// A public or protected method or constructor; a method of an interface unless it is private.
fn visible(member: Node) -> bool {
    use crate::java::helpers::has_modifier;
    let interface = parent(member)
        .and_then(parent)
        .is_some_and(|holder| matches!(holder.kind(), "interface_declaration" | "annotation_type_declaration"));
    has_modifier(member, "public")
        || has_modifier(member, "protected")
        || (interface && !has_modifier(member, "private"))
}

impl<'c, 'a> Walk<'c, 'a> {
    /// The members of a class declared in code: each method on its own, locals around read from `val$` fields.
    pub fn class_body(&mut self, body: Node<'a>) {
        let saved = (std::mem::take(&mut self.env), self.frame, self.public);
        for member in named_children(body) {
            self.env = Default::default();
            self.frame = Frame::Captured;
            self.member(member);
        }
        (self.env, self.frame, self.public) = saved;
    }

    /// One member: parameters first, then its code.
    pub fn member(&mut self, member: Node<'a>) {
        let context = self.context;
        match member.kind() {
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                self.public = visible(member);
                if let Some(parameters) = member.child_by_field_name("parameters") {
                    for parameter in named_children(parameters) {
                        let named = parameter.child_by_field_name("name").or_else(|| {
                            children(parameter)
                                .into_iter()
                                .find(|child| child.kind() == "variable_declarator")
                                .and_then(|declarator| declarator.child_by_field_name("name"))
                        });
                        let Some(name) = named else { continue };
                        let generic = super::super::observed::generic_parameter(context, name, context.text(name));
                        let kind = match context.resolver.binding(name, context.text(name)) {
                            Some(crate::java::types::expr::Binding::Local(_)) if generic => {
                                Some(crate::java::types::model::Type::Variable(String::new()))
                            }
                            Some(crate::java::types::expr::Binding::Local(kind)) => kind,
                            _ => None,
                        };
                        let value = self.parameter(kind.clone());
                        self.declare(context.text(name), value, kind);
                    }
                }
                if let Some(body) = member.child_by_field_name("body") {
                    self.statement(body);
                }
            }
            "block" => {
                self.statement(member);
            }
            "static_initializer" => {
                for block in named_children(member)
                    .into_iter()
                    .filter(|child| child.kind() == "block")
                {
                    self.statement(block);
                }
            }
            "field_declaration" | "constant_declaration" => {
                for declarator in crate::java::helpers::declarators(member) {
                    if let Some(value) = declarator.child_by_field_name("value") {
                        self.env = Default::default();
                        self.eval(value);
                    }
                }
            }
            "enum_constant" => {
                for child in named_children(member) {
                    self.env = Default::default();
                    self.eval(child);
                }
            }
            "enum_body_declarations" => {
                for inner in named_children(member) {
                    self.env = Default::default();
                    self.member(inner);
                }
            }
            kind if CLASSES.contains(&kind) => {
                if let Some(body) = member.child_by_field_name("body") {
                    self.class_body(body);
                }
            }
            _ => {}
        }
    }
}
