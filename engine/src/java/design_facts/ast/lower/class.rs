//! Classes, records, enums and their members.
use super::super::{Class, FINAL, Flavor, Id, J, Kind, Mods, PRIVATE, PUBLIC, STATIC, Variable};
use super::{Lower, flavor, parts};
use crate::engine::source::children;
use tree_sitter::Node;

impl<'t> Lower<'_, 't> {
    pub(super) fn class(&mut self, node: Node<'t>) -> Id {
        let flavor = flavor(node.kind()).unwrap_or(Flavor::Class);
        let mods = self.mods(node);
        let mut bounds = Vec::new();
        let type_params = self.type_parameters(node, &mut bounds);
        let extends = if flavor == Flavor::Class {
            self.listed(node.child_by_field_name("superclass")).first().copied()
        } else {
            None
        };
        let implements = match flavor {
            Flavor::Interface => {
                let list = children(node)
                    .into_iter()
                    .find(|part| part.kind() == "extends_interfaces");
                self.listed(list)
            }
            Flavor::Annotation => Vec::new(),
            _ => self.listed(node.child_by_field_name("interfaces")),
        };
        let name = self.field(node, "name");
        let mut members = Vec::new();
        if flavor == Flavor::Record {
            for component in node.child_by_field_name("parameters").map_or_default(parts) {
                let id = self.parameter(component);
                if let Kind::Variable(variable) = &mut self.ast.nodes[id as usize].kind {
                    variable.mods.flags |= PRIVATE | FINAL;
                }
                members.push(id);
            }
        }
        self.members(node.child_by_field_name("body"), &name, &mut members);
        let class = Class {
            flavor,
            name,
            mods,
            type_params,
            bounds,
            extends,
            implements,
            members,
        };
        self.push(node, Kind::Class(Box::new(class)))
    }

    /// The members of a type body in source order: an enum's constants, then what follows its `;`.
    pub(super) fn members(&mut self, body: Option<Node<'t>>, owner: &str, members: &mut Vec<Id>) {
        for member in body.map_or_default(parts) {
            match member.kind() {
                "enum_body_declarations" => self.members(Some(member), owner, members),
                "enum_constant" => members.push(self.constant(member, owner)),
                "field_declaration" | "constant_declaration" => members.extend(self.variables(member)),
                "method_declaration" | "annotation_type_element_declaration" => {
                    members.push(self.callable(member, false))
                }
                "constructor_declaration" => members.push(self.callable(member, true)),
                "compact_constructor_declaration" => {
                    let id = self.callable(member, true);
                    self.compact_parameters(id, members);
                    members.push(id);
                }
                "static_initializer" | "block" => {
                    let block = parts(member)
                        .into_iter()
                        .find(|part| part.kind() == "block")
                        .unwrap_or(member);
                    members.push(self.block(block));
                }
                kind if flavor(kind).is_some() => members.push(self.class(member)),
                _ => {}
            }
        }
    }

    /// javac gives a compact constructor the record's components as parameters.
    pub(super) fn compact_parameters(&mut self, constructor: Id, components: &[Id]) {
        let mut params = Vec::new();
        for component in components {
            let J {
                node,
                kind: Kind::Variable(variable),
                ..
            } = self.ast.at(*component)
            else {
                continue;
            };
            if variable.mods.has(STATIC) {
                continue;
            }
            let (node, name, ty, varargs) = (*node, variable.name.clone(), variable.ty, variable.varargs);
            let copy = Variable {
                name,
                mods: Mods::default(),
                ty,
                init: None,
                varargs,
            };
            params.push(self.push(node, Kind::Variable(Box::new(copy))));
        }
        if let Kind::Method(method) = &mut self.ast.nodes[constructor as usize].kind {
            method.params = params;
        }
    }

    pub(super) fn constant(&mut self, node: Node<'t>, owner: &str) -> Id {
        let mods = self.mods(node);
        let mods = Mods {
            flags: PUBLIC | STATIC | FINAL,
            ..mods
        };
        let name = self.field(node, "name");
        let name_node = node.child_by_field_name("name").unwrap_or(node);
        let ty = self.push(name_node, Kind::Identifier(owner.to_string()));
        let creator = self.push(name_node, Kind::Identifier(owner.to_string()));
        let arguments = node.child_by_field_name("arguments").map_or_default(parts);
        let arguments = arguments
            .into_iter()
            .map(|argument| self.expression(argument))
            .collect();
        let body = node.child_by_field_name("body").map(|body| self.anonymous(body));
        let init = self.push(
            node,
            Kind::NewClass {
                enclosing: None,
                ty: creator,
                arguments,
                body,
            },
        );
        let variable = Variable {
            name,
            mods,
            ty: Some(ty),
            init: Some(init),
            varargs: false,
        };
        self.push(node, Kind::Variable(Box::new(variable)))
    }

    pub(super) fn anonymous(&mut self, body: Node<'t>) -> Id {
        let mut members = Vec::new();
        self.members(Some(body), "", &mut members);
        let class = Class {
            flavor: Flavor::Class,
            name: String::new(),
            mods: Mods::default(),
            type_params: Vec::new(),
            bounds: Vec::new(),
            extends: None,
            implements: Vec::new(),
            members,
        };
        self.push(body, Kind::Class(Box::new(class)))
    }
}
