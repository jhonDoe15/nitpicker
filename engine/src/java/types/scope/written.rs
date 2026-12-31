//! Supertypes and bounds of source classes as they are written, with their type arguments.
use super::{Resolver, unannotated};
use crate::engine::source::{children, named_children};
use crate::java::fields::Fields;
use crate::java::types::model::{OBJECT, Type};
use tree_sitter::Node;

impl Resolver<'_> {
    /// The type an anonymous class extends. `new Foo<>() {}`: the diamond stands for type arguments, so the parent is
    /// not a raw type. `outer.new Inner() {}` takes `Inner` from the member classes of the type of `outer`, as the
    /// constructor does.
    pub(super) fn created(&self, creation: Node) -> Option<Type> {
        let written = creation.field("type")?;
        let kind = match self.written_creation(creation) {
            Some(kind @ Type::Class(..)) => kind,
            _ => self.written(written, true)?,
        };
        let diamond = written.kind() == "generic_type" && matches!(&kind, Type::Class(_, given) if given.is_empty());
        Some(if diamond {
            self.index.declared(&kind.name())
        } else {
            kind
        })
    }

    /// `bounded_supers` for an anonymous class: what it extends with the type variables of the code around it kept
    /// too, which `created` gives by their bounds.
    pub(super) fn bounded_creation(&self, creation: Node, base: Option<&Type>) -> Vec<Type> {
        let Some(written) = creation
            .field("type")
            .filter(|written| written.kind() == "generic_type")
        else {
            return Vec::new();
        };
        let kind = if self.file.text_of(written).contains('?') {
            self.wildcards().written(written, true)
        } else {
            self.written(written, true)
        };
        let is_fuller = |kind: &Type| {
            let is_diamond = matches!(kind, Type::Class(_, given) if given.is_empty());
            !is_diamond && base.is_some_and(|base| base.name() == kind.name() && base != kind)
        };
        kind.filter(is_fuller).into_iter().collect()
    }

    /// The first bound of each type parameter with its type arguments; nothing when no bound has any.
    pub(super) fn declared_bounds(&self, declaration: Node) -> Vec<Type> {
        let list = children(declaration)
            .into_iter()
            .find(|child| child.kind() == "type_parameters");
        let bounds: Vec<Option<Node>> = list
            .map_or_default(children)
            .into_iter()
            .filter(|child| child.kind() == "type_parameter")
            .map(first_bound)
            .collect();
        if !bounds.iter().flatten().any(|bound| bound.kind() == "generic_type") {
            return Vec::new();
        }
        let read = |bound: Option<Node>| bound.and_then(|bound| self.written(bound, true));
        bounds
            .into_iter()
            .map(|bound| read(bound).unwrap_or_else(|| Type::class(OBJECT)))
            .collect()
    }
}

fn first_bound(parameter: Node) -> Option<Node> {
    let list = children(parameter)
        .into_iter()
        .find(|child| child.kind() == "type_bound")?;
    named_children(list).into_iter().next().map(unannotated)
}
