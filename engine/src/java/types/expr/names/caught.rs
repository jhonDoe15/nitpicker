//! The parameter of a catch clause.
use super::Lookup;
use crate::engine::source::{children, named_children};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

fn part<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    children(node).into_iter().find(|part| part.kind() == kind)
}

impl<'a> Resolver<'a> {
    pub(super) fn caught(&self, clause: Node, lookup: &Lookup) -> Option<Binding<'a>> {
        let parameter = part(clause, "catch_formal_parameter").filter(|found| self.is_named(*found, lookup.name))?;
        let listed = named_children(part(parameter, "catch_type")?);
        let kinds = listed
            .iter()
            .filter_map(|kind| self.type_node(*kind))
            .collect::<Vec<_>>();
        let known = if kinds.len() == listed.len() {
            kinds.as_slice()
        } else {
            &[]
        };
        Some(Binding::Local(Some(match known {
            [one] => one.clone(),
            [first, ..] => Type::class(&self.shared_type(first, known)),
            [] => Type::class("java.lang.Throwable"),
        })))
    }

    /// The nearest superclass of `first` that all of the types have.
    fn shared_type(&self, first: &Type, kinds: &[Type]) -> String {
        let is_shared = |ancestor: &String| kinds.iter().all(|kind| self.index.is_subtype(&kind.name(), ancestor));
        self.index
            .superclasses(&first.name())
            .into_iter()
            .find(is_shared)
            .unwrap_or_else(|| "java.lang.Throwable".to_string())
    }
}
