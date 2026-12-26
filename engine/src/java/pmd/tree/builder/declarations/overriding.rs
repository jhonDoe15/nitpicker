//! Whether a method overrides one of a supertype.
use super::super::Builder;
use super::parameters::{formals, written_type};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::Up;
use crate::java::fields::Fields;
use crate::java::pmd::overridden::{Fit, Written, fit, shape};
use crate::java::types::model::{Bindings, ClassInfo, Method, Type, flag};
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

/// What another method must have to be the overridden one, before its signature is compared.
struct Wanted<'w> {
    name: &'w str,
    arity: usize,
    package: &'w str,
    is_in_interface: bool,
}

impl Wanted<'_> {
    fn allows(&self, ancestor: &ClassInfo, known: &Method) -> bool {
        let is_hidden = known.package_private && ancestor.package != self.package;
        let is_left_out =
            self.is_in_interface && ancestor.name == "java.lang.Object" && known.flags & flag::PUBLIC == 0;
        known.name == self.name
            && known.parameters.len() == self.arity
            && !(is_hidden || is_left_out || known.is_static || known.is_private)
    }
}

impl Builder<'_, '_> {
    /// A method of a supertype of the class around the declaration has a signature this one is a subsignature of.
    /// A method that fits only through erasure does not count when another method of the class has the same
    /// signature as the inherited one, as PMD reads that name clash.
    pub fn overrides(&self, method: Node, name: &str, arity: usize) -> bool {
        let Some(own) = enclosing_type(self.file, self.resolver.scope, method) else {
            return false;
        };
        let index = self.resolver.index;
        let info = index.get(&own);
        let parameters = info.map_or_default(|info| info.type_parameters.clone());
        let variables = parameters
            .iter()
            .map(|(name, _)| Type::Variable(name.clone()))
            .collect();
        let receiver = Type::Class(own.clone(), variables);
        let bounds: Bindings = parameters.into_iter().collect();
        let written = self.written_signature(method);
        let siblings = self.namesakes(method, name, arity);
        let wanted = Wanted {
            name,
            arity,
            package: info.map_or("", |info| &info.package),
            is_in_interface: info.is_some_and(|info| info.is_interface),
        };
        let ancestors = index.lineage(&own);
        ancestors
            .iter()
            .skip(1)
            .filter_map(|name| index.get(name))
            .any(|ancestor| {
                let map = index.member_map(&receiver, &ancestor.name);
                let is_same = |ours: &Written, known| fit(ours, known, &map, &bounds) == Some(Fit::Same);
                ancestor
                    .methods
                    .iter()
                    .filter(|known| wanted.allows(ancestor, known))
                    .any(|known| match fit(&written, known, &map, &bounds) {
                        Some(Fit::Same) => true,
                        Some(Fit::Erased) => !siblings.iter().any(|sibling| is_same(sibling, known)),
                        None => false,
                    })
            })
    }

    /// The signatures of the other methods of the class with this name and number of parameters.
    fn namesakes(&self, method: Node, name: &str, arity: usize) -> Vec<Written> {
        let members = method.up().map_or_default(code_children);
        members
            .into_iter()
            .filter(|kid| kid.id() != method.id() && kid.kind() == "method_declaration")
            .filter(|kid| kid.field("name").is_some_and(|named| self.text(named) == name))
            .map(|kid| self.written_signature(kid))
            .filter(|sibling| sibling.parameters.len() == arity)
            .collect()
    }

    /// The parameter types, type variables and their bounds a method declaration writes.
    fn written_signature(&self, method: Node) -> Written {
        let parameters = method.field("parameters");
        let formals: Vec<Node> = parameters.map(formals).into_iter().flatten().collect();
        let shape_of = |parameter: &Node| {
            let written = written_type(*parameter);
            written.map_or_default(|written| shape(self.text(written)))
        };
        let mut declared = method.field("type_parameters").map_or_default(code_children);
        declared.retain(|kid| kid.kind() == "type_parameter");
        let name_of = |parameter: &Node| {
            let mut parts = code_children(*parameter).into_iter();
            let name = parts.find(|part| matches!(part.kind(), "type_identifier" | "identifier"))?;
            Some(self.text(name).to_string())
        };
        Written {
            parameters: formals
                .iter()
                .map(|parameter| self.parameter_types(*parameter))
                .collect(),
            variables: declared.iter().filter_map(name_of).collect(),
            bounds: declared.iter().map(|kid| self.resolver.bound(*kid)).collect(),
            shapes: formals.iter().map(shape_of).collect(),
        }
    }

    /// The erased and the generic type of a parameter.
    fn parameter_types(&self, parameter: Node) -> (Option<Type>, Option<Type>) {
        let resolver = self.resolver;
        if parameter.kind() != "spread_parameter" {
            return (
                resolver.declared_type(parameter, None),
                resolver.generic_declared_type(parameter, None),
            );
        }
        let array = |kind: Type| Type::Array(Box::new(kind));
        let written = written_type(parameter);
        (
            written.and_then(|written| resolver.type_node(written)).map(array),
            written
                .and_then(|written| resolver.generic_type_node(written))
                .map(array),
        )
    }
}
