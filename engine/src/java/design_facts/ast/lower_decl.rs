//! Types, methods, variables and annotations.
use super::{Ast, Class, FINAL, Flavor, Id, J, Kind, Method, Mods, PRIVATE, PROTECTED, PUBLIC, STATIC};
use super::{SYNCHRONIZED, Variable};
use crate::engine::source::{children, named_children};
use crate::java::helpers::{modifiers, parameter_name};
use tree_sitter::Node;

pub(super) fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The named children of a node but its comments.
pub(super) fn parts(node: Node<'_>) -> Vec<Node<'_>> {
    named_children(node).into_iter().filter(|child| !is_comment(*child)).collect()
}

pub(super) fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

pub(super) fn flavor(node_kind: &str) -> Option<Flavor> {
    match node_kind {
        "class_declaration" => Some(Flavor::Class),
        "interface_declaration" => Some(Flavor::Interface),
        "enum_declaration" => Some(Flavor::Enum),
        "record_declaration" => Some(Flavor::Record),
        "annotation_type_declaration" => Some(Flavor::Annotation),
        _ => None,
    }
}

/// The top-level types of a file.
pub(crate) fn lower_unit<'t>(ast: &mut Ast<'t>, unit: usize) -> Vec<Id> {
    let sources = ast.sources;
    let mut lower = Lower { ast, unit };
    let types = parts(sources[unit].tree.root_node()).into_iter().filter(|node| flavor(node.kind()).is_some());
    types.map(|node| lower.class(node)).collect()
}

pub(super) struct Lower<'a, 't> {
    pub ast: &'a mut Ast<'t>,
    pub unit: usize,
}

impl<'t> Lower<'_, 't> {
    pub(super) fn push(&mut self, node: Node<'t>, kind: Kind) -> Id {
        let id = self.ast.nodes.len() as Id;
        self.ast.nodes.push(J {
            kind,
            unit: self.unit,
            node,
            start: node.start_byte(),
            end: node.end_byte(),
            line: node.start_position().row + 1,
        });
        id
    }

    pub(super) fn text(&self, node: Node) -> String {
        self.ast.sources[self.unit].text_of(node).to_string()
    }

    pub(super) fn field(&self, node: Node<'t>, name: &str) -> String {
        node.child_by_field_name(name).map_or_default(|child| self.text(child))
    }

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

    fn element(&mut self, node: Node<'t>) -> Id {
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

    fn type_parameters(&mut self, node: Node<'t>, bounds: &mut Vec<Id>) -> Vec<String> {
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
    fn listed(&mut self, holder: Option<Node<'t>>) -> Vec<Id> {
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
                let list = children(node).into_iter().find(|part| part.kind() == "extends_interfaces");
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
        let class = Class { flavor, name, mods, type_params, bounds, extends, implements, members };
        self.push(node, Kind::Class(Box::new(class)))
    }

    /// The members of a type body in source order: an enum's constants, then what follows its `;`.
    pub(super) fn members(&mut self, body: Option<Node<'t>>, owner: &str, members: &mut Vec<Id>) {
        for member in body.map_or_default(parts) {
            match member.kind() {
                "enum_body_declarations" => self.members(Some(member), owner, members),
                "enum_constant" => members.push(self.constant(member, owner)),
                "field_declaration" | "constant_declaration" => members.extend(self.variables(member)),
                "method_declaration" | "annotation_type_element_declaration" => members.push(self.callable(member, false)),
                "constructor_declaration" => members.push(self.callable(member, true)),
                "compact_constructor_declaration" => {
                    let id = self.callable(member, true);
                    self.compact_parameters(id, members);
                    members.push(id);
                }
                "static_initializer" | "block" => {
                    let block = parts(member).into_iter().find(|part| part.kind() == "block").unwrap_or(member);
                    members.push(self.block(block));
                }
                kind if flavor(kind).is_some() => members.push(self.class(member)),
                _ => {}
            }
        }
    }

    /// javac gives a compact constructor the record's components as parameters.
    fn compact_parameters(&mut self, constructor: Id, components: &[Id]) {
        let mut params = Vec::new();
        for component in components {
            let J { node, kind: Kind::Variable(variable), .. } = self.ast.at(*component) else {
                continue;
            };
            if variable.mods.has(STATIC) {
                continue;
            }
            let (node, name, ty, varargs) = (*node, variable.name.clone(), variable.ty, variable.varargs);
            let copy = Variable { name, mods: Mods::default(), ty, init: None, varargs };
            params.push(self.push(node, Kind::Variable(Box::new(copy))));
        }
        if let Kind::Method(method) = &mut self.ast.nodes[constructor as usize].kind {
            method.params = params;
        }
    }

    fn constant(&mut self, node: Node<'t>, owner: &str) -> Id {
        let mods = self.mods(node);
        let mods = Mods { flags: PUBLIC | STATIC | FINAL, ..mods };
        let name = self.field(node, "name");
        let name_node = node.child_by_field_name("name").unwrap_or(node);
        let ty = self.push(name_node, Kind::Identifier(owner.to_string()));
        let creator = self.push(name_node, Kind::Identifier(owner.to_string()));
        let arguments = node.child_by_field_name("arguments").map_or_default(parts);
        let arguments = arguments.into_iter().map(|argument| self.expression(argument)).collect();
        let body = node.child_by_field_name("body").map(|body| self.anonymous(body));
        let init = self.push(node, Kind::NewClass { enclosing: None, ty: creator, arguments, body });
        let variable = Variable { name, mods, ty: Some(ty), init: Some(init), varargs: false };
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

    /// The written type of a declarator: the base type wrapped once for each `[]` behind the name.
    pub(super) fn with_dimensions(&mut self, mut ty: Id, dimensions: Option<Node<'t>>) -> Id {
        let count = crate::java::helpers::dimension_count(dimensions);
        for _ in 0..count {
            let node = self.ast.at(ty).node;
            ty = self.push(node, Kind::ArrayType(ty));
        }
        ty
    }

    /// One variable for each declarator of a field or local variable declaration.
    pub(super) fn variables(&mut self, declaration: Node<'t>) -> Vec<Id> {
        let written = declaration.child_by_field_name("type");
        let declarators = children(declaration).into_iter().filter(|part| part.kind() == "variable_declarator");
        let mut found = Vec::new();
        for declarator in declarators {
            let mods = self.mods(declaration);
            let ty = written.and_then(|written| self.declared_type(written));
            let ty = ty.map(|ty| self.with_dimensions(ty, declarator.child_by_field_name("dimensions")));
            let init = declarator.child_by_field_name("value").map(|value| self.expression(value));
            let name = self.field(declarator, "name");
            let variable = Variable { name, mods, ty, init, varargs: false };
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
            let declarator = parts(node).into_iter().find(|part| part.kind() == "variable_declarator");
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
        let variable = Variable { name, mods, ty, init, varargs };
        self.push(node, Kind::Variable(Box::new(variable)))
    }

    fn callable(&mut self, node: Node<'t>, constructor: bool) -> Id {
        let mods = self.mods(node);
        let mut bounds = Vec::new();
        let type_params = self.type_parameters(node, &mut bounds);
        let returns = if constructor { None } else { node.child_by_field_name("type") };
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
        let written = written.into_iter().filter(|p| matches!(p.kind(), "formal_parameter" | "spread_parameter"));
        let params = written.map(|parameter| self.parameter(parameter)).collect();
        let body = node.child_by_field_name("body").map(|body| self.block(body));
        let name = if constructor { "<init>".to_string() } else { self.field(node, "name") };
        let method = Method { name, mods, type_params, bounds, returns, params, body };
        self.push(node, Kind::Method(Box::new(method)))
    }
}
