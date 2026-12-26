//! The pattern variables of a method or type.
use crate::engine::source::{named_children, parent};
use crate::java::fields::Fields;
use crate::java::types::expr::patterns::sites;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use std::rc::Rc;
use tree_sitter::Node;

/// A pattern variable: where its pattern starts, its name and its type.
type Pattern = (usize, String, Option<Type>);

impl Resolver<'_> {
    /// The nearest method, constructor or class body around a node, with its pattern variables.
    pub(in crate::java::types::expr) fn patterns_around<'n>(
        &self,
        usage: Node<'n>,
    ) -> Option<(Node<'n>, Rc<Vec<Pattern>>)> {
        let node = std::iter::successors(parent(usage), |node| parent(*node)).find(|node| {
            matches!(
                node.kind(),
                "method_declaration" | "constructor_declaration" | "class_body" | "enum_body" | "program"
            )
        })?;
        if let Some(known) = self.patterns.borrow().get(&node.id()).cloned() {
            return Some((node, known));
        }
        let sites = sites(self.file, node).into_iter();
        let listed = Rc::new(sites.filter_map(|site| self.pattern(site)).collect::<Vec<_>>());
        self.patterns.borrow_mut().insert(node.id(), listed.clone());
        Some((node, listed))
    }

    fn pattern(&self, site: Node) -> Option<Pattern> {
        let listed = |named: Node, kind: Option<Type>| {
            let name = self.file.text_of(named).to_string();
            Some((site.start_byte(), name, kind))
        };
        if site.kind() == "instanceof_expression" {
            let named = site.field("name")?;
            return listed(named, site.field("right").and_then(|kind| self.type_node(kind)));
        }
        let mut parts = named_children(site);
        parts.retain(|part| !part.kind().ends_with("comment"));
        match parts.as_slice() {
            [.., written, named] if site.kind() == "type_pattern" => listed(*named, self.type_node(*written)),
            [written, named] if self.file.text_of(*written) == "var" => listed(*named, self.record_component(site)),
            [written, named] => listed(*named, self.type_node(*written)),
            _ => None,
        }
    }
}
