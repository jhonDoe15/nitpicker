//! Modifiers, annotations, variables and methods.
use super::super::{FINAL, Id, Kind, Method, Mods, PRIVATE, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, Variable};
use super::{Lower, is_annotation, parts};
use crate::engine::source::children;
use crate::java::helpers::{modifiers, parameter_name};
use tree_sitter::Node;

impl<'t> Lower<'_, 't> {
    pub(super) fn mods(&mut self, declaration: Node<'t>) -> Mods {
        let mut mods = Mods::default();
        let Some(holder) = modifiers(declaration) else {
            return mods;
        };
        for part in children(holder) {
            mods.flags |= match part.kind() {
                "public" => PUBLIC,
                "private" => PRIVATE,
                "protected" => PROTECTED,
                "static" => STATIC,
                "final" => FINAL,
                "synchronized" => SYNCHRONIZED,
                _ => 0,
            };
            if is_annotation(part) {
                let annotation = self.annotation(part);
                mods.annotations.push(annotation);
            }
        }
        mods
    }

    pub(super) fn annotation(&mut self, node: Node<'t>) -> Id {
        let name = node.child_by_field_name("name").unwrap_or(node);
        let name = self.name(name);
        let arguments = node.child_by_field_name("arguments").map_or_default(parts);
        let arguments = arguments.into_iter().map(|argument| self.element(argument)).collect();
        self.push(node, Kind::Annotation(name, arguments))
    }

    pub(super) fn element(&mut self, node: Node<'t>) -> Id {
        match node.kind() {
            "element_value_pair" => {
                let key = node.child_by_field_name("key").unwrap_or(node);
                let key_text = self.text(key);
                let key = self.push(key, Kind::Identifier(key_text));
                let value = node.child_by_field_name("value").map(|value| self.element(value));
                let value = value.unwrap_or_else(|| self.push(node, Kind::Empty));
                self.push(node, Kind::Assign(key, value))
            }
            "element_value_array_initializer" => {
                let all = parts(node).into_iter().map(|part| self.element(part)).collect();
                self.push(node, Kind::NewArray(all))
            }
            "annotation" | "marker_annotation" => self.annotation(node),
            _ => self.expression(node),
        }
    }

    pub(super) fn type_parameters(&mut self, node: Node<'t>, bounds: &mut Vec<Id>) -> Vec<String> {
        let mut names = Vec::new();
        for parameter in node.child_by_field_name("type_parameters").map_or_default(parts) {
            for part in parts(parameter) {
                match part.kind() {
                    "type_identifier" => names.push(self.text(part)),
                    "type_bound" => {
                        for bound in parts(part) {
                            bounds.push(self.ty(bound));
                        }
                    }
                    _ => {}
                }
            }
        }
        names
    }

    /// The types listed under a `superclass`, `super_interfaces`, `extends_interfaces` or `throws` node.
    pub(super) fn listed(&mut self, holder: Option<Node<'t>>) -> Vec<Id> {
        let mut found = Vec::new();
        for part in holder.map_or_default(parts) {
            if part.kind() == "type_list" {
                found.extend(parts(part).into_iter().map(|one| self.ty(one)));
            } else {
                found.push(self.ty(part));
            }
        }
        found
    }

    /// One variable for each declarator of a field or local variable declaration.
    pub(super) fn variables(&mut self, declaration: Node<'t>) -> Vec<Id> {
        let written = declaration.child_by_field_name("type");
        let declarators = children(declaration)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator");
        let mut found = Vec::new();
        for declarator in declarators {
            let mods = self.mods(declaration);
            let ty = written.and_then(|written| self.declared_type(written));
            let ty = ty.map(|ty| self.with_dimensions(ty, declarator.child_by_field_name("dimensions")));
            let init = declarator
                .child_by_field_name("value")
                .map(|value| self.expression(value));
            let name = self.field(declarator, "name");
            let variable = Variable {
                name,
                mods,
                ty,
                init,
                varargs: false,
            };
            let id = self.push(declaration, Kind::Variable(Box::new(variable)));
            found.push(id);
        }
        found
    }

    /// A formal parameter, record component, catch parameter or resource declaration.
    pub(super) fn parameter(&mut self, node: Node<'t>) -> Id {
        let mods = self.mods(node);
        let varargs = node.kind() == "spread_parameter";
        let written = node.child_by_field_name("type").or_else(|| {
            let outside = ["modifiers", "variable_declarator", "annotation", "marker_annotation"];
            parts(node).into_iter().find(|part| !outside.contains(&part.kind()))
        });
        let dimensions = if varargs {
            let declarator = parts(node)
                .into_iter()
                .find(|part| part.kind() == "variable_declarator");
            declarator.and_then(|declarator| declarator.child_by_field_name("dimensions"))
        } else {
            node.child_by_field_name("dimensions")
        };
        let mut ty = written.and_then(|written| self.declared_type(written));
        ty = ty.map(|ty| self.with_dimensions(ty, dimensions));
        if varargs {
            ty = ty.map(|ty| self.push(self.ast.at(ty).node, Kind::ArrayType(ty)));
        }
        let name = parameter_name(node).map_or_default(|name| self.text(name));
        let init = node.child_by_field_name("value").map(|value| self.expression(value));
        let variable = Variable {
            name,
            mods,
            ty,
            init,
            varargs,
        };
        self.push(node, Kind::Variable(Box::new(variable)))
    }

    pub(super) fn callable(&mut self, node: Node<'t>, constructor: bool) -> Id {
        let mods = self.mods(node);
        let mut bounds = Vec::new();
        let type_params = self.type_parameters(node, &mut bounds);
        let returns = if constructor {
            None
        } else {
            node.child_by_field_name("type")
        };
        let returns = returns.map(|written| {
            let ty = self.ty(written);
            self.with_dimensions(ty, node.child_by_field_name("dimensions"))
        });
        if let Some(returns) = returns {
            bounds.insert(0, returns);
        }
        let throws = children(node).into_iter().find(|part| part.kind() == "throws");
        bounds.extend(self.listed(throws));
        let written = node.child_by_field_name("parameters").map_or_default(parts);
        let written = written
            .into_iter()
            .filter(|p| matches!(p.kind(), "formal_parameter" | "spread_parameter"));
        let params = written.map(|parameter| self.parameter(parameter)).collect();
        let body = node.child_by_field_name("body").map(|body| self.block(body));
        let name = if constructor {
            "<init>".to_string()
        } else {
            self.field(node, "name")
        };
        let method = Method {
            name,
            mods,
            type_params,
            bounds,
            returns,
            params,
            body,
        };
        self.push(node, Kind::Method(Box::new(method)))
    }
}
