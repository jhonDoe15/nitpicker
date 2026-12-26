//! What is known about the parameters of a body where it starts.
use super::super::{Flow, sites};
use super::{NONNULL, NULLABLE, Store, write};
use crate::engine::source::{children, parent};
use crate::java::helpers::{marked_nullable, spread_marked_nullable};
use tree_sitter::Node;

/// The parameters of a body: a compact constructor has those of its record.
fn listed<'t>(node: Node<'t>, own: Option<Node<'t>>) -> Option<Node<'t>> {
    if node.kind() == "compact_constructor_declaration" {
        return parent(node).and_then(parent)?.child_by_field_name("parameters");
    }
    own
}

fn name(parameter: Node) -> Option<Node> {
    parameter.child_by_field_name("name").or_else(|| {
        children(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|part| part.child_by_field_name("name"))
    })
}

impl<'a, 't> Flow<'a, 't> {
    pub fn start_parameters(&mut self, node: Node<'t>, own: Option<Node<'t>>, start: &mut Store) {
        let file = self.context.file;
        let inherited = self.inherited(node);
        let Some(parameters) = listed(node, own) else { return };
        let mut implicit = 0usize;
        for parameter in children(parameters) {
            let (name, nullable) = match parameter.kind() {
                "identifier" => {
                    implicit += 1;
                    let nullable = implicit <= 64 && inherited & (1 << (implicit - 1)) != 0;
                    (Some(parameter), nullable)
                }
                "formal_parameter" => (name(parameter), marked_nullable(file, parameter)),
                "spread_parameter" => (name(parameter), spread_marked_nullable(file, parameter)),
                _ => (None, false),
            };
            if let Some(name) = name {
                self.start_parameter(name, nullable, start);
            }
        }
        if parameters.kind() == "identifier" {
            self.start_parameter(parameters, inherited & 1 != 0, start);
        }
    }

    fn start_parameter(&mut self, name: Node, nullable: bool, start: &mut Store) {
        let path = self.local(name);
        write(start, path, if nullable { NULLABLE } else { NONNULL });
    }

    /// An implicitly typed lambda parameter takes what the functional interface's method says about it.
    fn inherited(&self, node: Node) -> u64 {
        if node.kind() != "lambda_expression" {
            return 0;
        }
        let resolver = self.context.resolver;
        let target = resolver.lambda_target(node);
        let found = target
            .as_ref()
            .and_then(|target| resolver.index.functional_method(&target.name()));
        found.map_or(0, |(declaring, method)| {
            sites::accepted(self.context, &declaring.name, method)
        })
    }
}
