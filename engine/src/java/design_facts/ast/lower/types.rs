//! Types, names and patterns.
use super::super::{Id, Kind, Mods, Variable};
use super::{Lower, is_annotation, parts};
use crate::engine::source::children;
use tree_sitter::Node;

pub(super) const TYPE_KINDS: &[&str] = &[
    "generic_type",
    "array_type",
    "scoped_type_identifier",
    "annotated_type",
    "integral_type",
    "floating_point_type",
    "boolean_type",
    "type_identifier",
];

impl<'t> Lower<'_, 't> {
    pub(super) fn ty(&mut self, node: Node<'t>) -> Id {
        let kind = match node.kind() {
            "type_identifier" | "identifier" => Kind::Identifier(self.text(node)),
            "scoped_identifier" => return self.name(node),
            "integral_type" | "floating_point_type" | "boolean_type" | "void_type" => Kind::Primitive(self.text(node)),
            "scoped_type_identifier" => {
                let items: Vec<Node> = parts(node).into_iter().filter(|part| !is_annotation(*part)).collect();
                let [first, .., last] = items[..] else {
                    return self.expression(node);
                };
                Kind::Select(self.ty(first), self.text(last))
            }
            "generic_type" => {
                let mut items = parts(node).into_iter();
                let Some(base) = items.next() else {
                    return self.expression(node);
                };
                let base = self.ty(base);
                let arguments = items.flat_map(parts).filter(|part| !is_annotation(*part));
                Kind::Parameterized(base, arguments.map(|argument| self.ty(argument)).collect())
            }
            "array_type" => {
                let Some(element) = node.child_by_field_name("element") else {
                    return self.expression(node);
                };
                let element = self.ty(element);
                return self.with_dimensions(element, node.child_by_field_name("dimensions"));
            }
            "annotated_type" => match parts(node).into_iter().rfind(|part| !is_annotation(*part)) {
                Some(inner) => Kind::Annotated(self.ty(inner)),
                None => Kind::Empty,
            },
            "wildcard" => {
                let upper = children(node).iter().any(|part| part.kind() == "super");
                let bound = parts(node)
                    .into_iter()
                    .rfind(|part| !is_annotation(*part) && part.kind() != "super");
                Kind::Wildcard(bound.map(|bound| (upper, self.ty(bound))))
            }
            _ => return self.expression(node),
        };
        self.push(node, kind)
    }

    /// The written type of a variable, absent for `var`.
    pub(super) fn declared_type(&mut self, written: Node<'t>) -> Option<Id> {
        (self.text(written) != "var").then(|| self.ty(written))
    }

    /// A dotted name outside an expression, as an annotation's type is.
    pub(super) fn name(&mut self, node: Node<'t>) -> Id {
        match (node.child_by_field_name("scope"), node.child_by_field_name("name")) {
            (Some(scope), Some(name)) if node.kind() == "scoped_identifier" => {
                let scope = self.name(scope);
                let name = self.text(name);
                self.push(node, Kind::Select(scope, name))
            }
            _ => {
                let text = self.text(node);
                self.push(node, Kind::Identifier(text))
            }
        }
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

    pub(super) fn instance_of(&mut self, node: Node<'t>) -> Kind {
        let left = self.operand(node, "left");
        if let Some(pattern) = node.child_by_field_name("pattern") {
            return Kind::InstanceOf(left, self.pattern(pattern));
        }
        let ty = match node.child_by_field_name("right") {
            Some(right) => self.ty(right),
            None => self.push(node, Kind::Empty),
        };
        let Some(name) = node.child_by_field_name("name") else {
            return Kind::InstanceOf(left, ty);
        };
        let binding = self.binding(name, ty);
        Kind::InstanceOf(left, binding)
    }

    pub(super) fn binding(&mut self, name: Node<'t>, ty: Id) -> Id {
        let text = self.text(name);
        let inferred = matches!(self.ast.kind(ty), Kind::Identifier(word) if word == "var");
        let ty = (!inferred).then_some(ty);
        let variable = Variable {
            name: text,
            mods: Mods::default(),
            ty,
            init: None,
            varargs: false,
        };
        let variable = self.push(name, Kind::Variable(Box::new(variable)));
        self.push(name, Kind::BindingPattern(variable))
    }

    pub(super) fn pattern(&mut self, node: Node<'t>) -> Id {
        let items = parts(node);
        match node.kind() {
            "type_pattern" | "record_pattern_component" => match items[..] {
                [.., ty, name] => {
                    let ty = self.ty(ty);
                    self.binding(name, ty)
                }
                _ => self.push(node, Kind::Empty),
            },
            "record_pattern" => {
                let Some(ty) = items.first() else {
                    return self.push(node, Kind::Empty);
                };
                let ty = self.ty(*ty);
                let body = items.iter().find(|part| part.kind() == "record_pattern_body");
                let nested = body.copied().map_or_default(parts);
                let nested = nested.into_iter().map(|part| self.pattern(part)).collect();
                self.push(node, Kind::RecordPattern(ty, nested))
            }
            _ => match items.first() {
                Some(inner) => self.pattern(*inner),
                None => self.push(node, Kind::Empty),
            },
        }
    }
}
