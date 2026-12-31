//! The fields, methods and constructors a class declares in its source, with the ones javac adds to it.
mod added;
mod parts;

use super::Resolver;
use crate::engine::source::{children, walk};
use crate::java::fields::Fields;
use crate::java::helpers::{body_children, class_body, declarators, has_modifier, marked_nullable};
use crate::java::types::deprecation;
use crate::java::types::model::{
    BoundedMember, ClassInfo, Field, Method, MethodParts, Type, flag, setter_name,
};
use crate::java::types::scope::type_parameter;
use added::{add_default_constructor, add_enum_methods};
use parts::{access, plain, valueless, when};
use tree_sitter::Node;

impl Resolver<'_> {
    pub fn members(&self, declaration: Node, info: &mut ClassInfo) {
        if class_body(declaration).is_none() {
            return;
        }
        for member in body_children(declaration) {
            match member.kind() {
                "field_declaration" | "constant_declaration" => self.add_fields(member, info),
                "enum_constant" => info.fields.extend(self.enum_constant(member, &info.name)),
                "method_declaration" | "annotation_type_element_declaration" => self.add_method(member, info),
                "constructor_declaration" => self.add_constructor(member, info),
                _ => {}
            }
        }
        let own = Type::class(&info.name);
        let setter = |method: &Method| !method.is_static && setter_name(&method.name) && method.returns != own;
        info.setter_like = info.methods.iter().any(setter);
        match declaration.kind() {
            "class_declaration" => add_default_constructor(info, access(declaration)),
            "enum_declaration" => {
                add_default_constructor(info, 2);
                add_enum_methods(info);
            }
            "record_declaration" => {
                self.add_canonical_constructor(declaration, info);
                for component in declaration.field("parameters").map_or_default(children) {
                    self.add_component(component, info);
                }
            }
            _ => {}
        }
    }

    fn flags(&self, member: Node, in_interface: bool) -> u32 {
        let words = [
            ("final", flag::FINAL),
            ("public", flag::PUBLIC),
            ("protected", flag::PROTECTED),
            ("static", flag::STATIC),
            ("abstract", flag::ABSTRACT),
            ("volatile", flag::VOLATILE),
        ];
        let modifiers = words
            .iter()
            .filter(|(word, _)| has_modifier(member, word))
            .fold(0, |bits, (_, bit)| bits | bit);
        modifiers
            | when(deprecation::annotated(self.file, member), flag::DEPRECATED)
            | when(marked_nullable(self.file, member), flag::NULLABLE)
            | when(self.check_for_null(member), flag::CHECK_FOR_NULL)
            | when(in_interface, flag::PUBLIC)
            | self.marks(member)
    }

    /// Whether a type is written with a wildcard in it.
    fn is_wild(&self, written: Node) -> bool {
        self.file.text_of(written).contains('?')
    }

    fn add_fields(&self, member: Node, info: &mut ClassInfo) {
        for declarator in declarators(member) {
            let Some(name) = declarator.field("name").map(|name| self.file.text_of(name)) else {
                continue;
            };
            let Some(kind) = self.declared(member, Some(declarator), false) else {
                continue;
            };
            if member.field("type").is_some_and(|written| self.is_wild(written))
                && let Some(kept) = self.wildcards().declared(member, Some(declarator), true)
            {
                info.bounded_members.push(BoundedMember {
                    name: name.to_string(),
                    parameters: None,
                    kind: kept,
                    formals: Vec::new(),
                });
            }
            let field = self.field_with((member, declarator), name, kind, info.is_interface);
            info.fields.push(field);
        }
    }

    fn field_with(&self, (member, declarator): (Node, Node), name: &str, kind: Type, in_interface: bool) -> Field {
        let has = |word: &str| has_modifier(member, word);
        let value = declarator.field("value");
        let last = value.filter(|_| in_interface || has("final"));
        let shared = last.filter(|_| in_interface || has("static"));
        let flags = self.flags(member, in_interface) | when(in_interface, flag::STATIC | flag::FINAL);
        let written = |value: Node| matches!(value.kind(), "true" | "false").then(|| value.kind().to_string());
        Field {
            constant: last.and_then(|value| self.joined(value).or_else(|| written(value))),
            number: last.and_then(|value| self.field_number(&kind, value)),
            fixed: shared.and_then(|value| {
                let mut uses = Vec::new();
                self.constant_shape(value, &mut uses).then_some(uses)
            }),
            strict: (matches!(&kind, Type::Primitive(_)) || kind.name() == "java.lang.String")
                && value.is_some_and(|value| value.kind() != "array_initializer"),
            is_private: has("private"),
            mock: self.plain_mock(member),
            annotations: self.field_annotations(member),
            guards: self.guard_exprs(member),
            folded: last.and_then(|value| self.fold(value)),
            null_constant: shared.is_some_and(|value| value.kind() == "null_literal"),
            flags,
            ..valueless(
                name.to_string(),
                kind.erased(),
                self.declared(member, Some(declarator), true).unwrap_or(kind),
            )
        }
    }

    fn enum_constant(&self, member: Node, class: &str) -> Option<Field> {
        let name = self.file.text_of(member.field("name")?).to_string();
        let own = Type::class(class);
        let deprecated = when(deprecation::annotated(self.file, member), flag::DEPRECATED);
        Some(Field {
            annotations: deprecation::marks(self.file, member),
            guards: self.guard_exprs(member),
            flags: flag::PUBLIC | flag::STATIC | flag::FINAL | flag::ENUM | deprecated,
            ..valueless(name, own.clone(), own)
        })
    }

    /// The type a method is written to return, with its type variables or without.
    fn returned(&self, member: Node, keep: bool) -> Type {
        let kind = member.field("type").and_then(|kind| self.written(kind, keep));
        self.with_dimensions(member, kind.unwrap_or(Type::class("?")))
    }

    fn add_method(&self, member: Node, info: &mut ClassInfo) {
        let Some(name) = member.field("name").map(|name| self.file.text_of(name)) else {
            return;
        };
        let has = |word: &str| has_modifier(member, word);
        let in_interface = info.is_interface;
        let bodiless = member.field("body").is_none();
        let declared = self.declared_parts(name, member, in_interface);
        if let Some(bounded) = self.bounded_method(name, member, &declared.parameters) {
            info.bounded_members.push(bounded);
        }
        info.methods.push(Method::from(MethodParts {
            returns: self.returned(member, false).erased(),
            generic_returns: self.returned(member, true),
            package_private: !in_interface && !has("public") && !has("protected") && !has("private"),
            is_static: has("static"),
            is_private: has("private"),
            is_abstract: bodiless && (in_interface || has("abstract")),
            starts: self.starts(member),
            flags: declared.flags | when(bodiless && in_interface, flag::ABSTRACT),
            ..declared
        }));
    }

    /// What a method and a constructor are both declared with.
    fn declared_parts(&self, name: &str, member: Node, in_interface: bool) -> MethodParts {
        let (parameters, generic_parameters, varargs) = self.parameters(member.field("parameters"));
        let (type_parameters, type_bounds) = self.own_parameters(member);
        MethodParts {
            generic_parameters,
            type_parameters,
            type_bounds,
            varargs,
            shown: self.shown_parameters(member),
            nullable_parameters: self.nullable_parameters(member),
            names: self.parameter_names(member),
            contract: self.contract(member),
            flags: self.flags(member, in_interface) | self.open_varargs(member),
            throws: self.thrown(member),
            detail: self.detail(member, in_interface),
            ..plain(name, parameters, Type::Primitive("void"))
        }
    }

    /// Whether a bound of one of the method's type parameters names another type variable.
    pub(super) fn linked_bounds(&self, member: Node) -> bool {
        let parameters = children(member)
            .into_iter()
            .filter(|child| child.kind() == "type_parameters")
            .flat_map(children)
            .filter(|child| child.kind() == "type_parameter");
        let mut linked = false;
        for parameter in parameters {
            let own = parameter.named_child(0).map(|name| self.file.text_of(name));
            for bound in children(parameter)
                .into_iter()
                .filter(|part| part.kind() == "type_bound")
            {
                walk(bound, |node| {
                    let name = self.file.text_of(node);
                    linked |= node.kind() == "type_identifier"
                        && Some(name) != own
                        && type_parameter(self.file, parameter, name).is_some();
                });
            }
        }
        linked
    }

    /// The method with its wildcards kept, when it is written with one.
    fn bounded_method(&self, name: &str, member: Node, parameters: &[Type]) -> Option<BoundedMember> {
        let wild_formals = member.field("parameters").filter(|list| self.is_wild(*list));
        let wild_result = member.field("type").filter(|written| self.is_wild(*written));
        if wild_formals.is_none() && wild_result.is_none() {
            return None;
        }
        let wild = self.wildcards();
        let kind = match wild_result {
            Some(written) => wild.with_dimensions(member, wild.written(written, true)?),
            None => self.returned(member, true),
        };
        Some(BoundedMember {
            name: name.to_string(),
            parameters: Some(parameters.to_vec()),
            kind,
            formals: wild_formals.map_or_default(|list| wild.parameters(Some(list)).1),
        })
    }

    fn add_constructor(&self, member: Node, info: &mut ClassInfo) {
        let declared = self.declared_parts("<init>", member, false);
        if let Some(list) = member.field("parameters").filter(|list| self.is_wild(*list)) {
            info.bounded_members.push(BoundedMember {
                name: "<init>".to_string(),
                parameters: Some(declared.parameters.clone()),
                kind: Type::Primitive("void"),
                formals: self.wildcards().parameters(Some(list)).1,
            });
        }
        let has = |word: &str| has_modifier(member, word);
        info.methods.push(Method::from(MethodParts {
            package_private: !has("public") && !has("protected") && !has("private"),
            is_private: has("private"),
            flags: declared.flags | when(has("private"), flag::PRIVATE),
            ..declared
        }));
    }
}
