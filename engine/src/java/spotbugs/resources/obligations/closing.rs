//! Try-with-resources closes its resources when control leaves the statement, not where they are declared: a resource
//! counts as closed on every edge from inside the statement to a block outside it, and on every way out of the body,
//! once its declaration has run.
use super::super::super::Context;
use super::policy::{self, RESULT_SET, STATEMENT};
use crate::engine::source::{named_children, walk};
use crate::java::flow::cfg::{Cfg, Exit};
use tree_sitter::Node;

const MOST: usize = 16;

struct Resource {
    id: usize,
    /// A resource naming a variable declared before the statement, open from the start of the statement.
    bare: bool,
    from: usize,
    to: usize,
    kinds: Vec<usize>,
}

pub struct Closing {
    resources: Vec<Resource>,
    entries: Vec<u16>,
}

fn kinds_of(context: &Context, resource: Node) -> Vec<usize> {
    let written = resource
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written));
    let kind = match written {
        Some(written) => policy::kind_of(context, &written.erased().name()),
        None => named_children(resource)
            .last()
            .and_then(|value| policy::kind_of_value(context, *value)),
    };
    let mut kinds: Vec<usize> = kind.into_iter().collect();
    if kind == Some(STATEMENT) {
        kinds.push(RESULT_SET);
    }
    kinds
}

/// Whether a statement belongs to a lambda or a class inside the body, which are followed on their own.
fn elsewhere(node: Node, body: Node) -> bool {
    let mut at = node.parent();
    while let Some(parent) = at.filter(|parent| parent.id() != body.id()) {
        if matches!(parent.kind(), "lambda_expression" | "class_body") {
            return true;
        }
        at = parent.parent();
    }
    false
}

impl Closing {
    pub fn of(context: &Context, body: Node, graph: &Cfg) -> Closing {
        let mut resources = Vec::new();
        walk(body, |node| {
            if node.kind() != "try_with_resources_statement" || elsewhere(node, body) {
                return;
            }
            let Some(end) = node.child_by_field_name("body").map(|block| block.end_byte()) else {
                return;
            };
            let listed = node
                .child_by_field_name("resources")
                .map(named_children)
                .unwrap_or_default();
            for resource in listed.into_iter().filter(|part| part.kind() == "resource") {
                let bare = resource.child_by_field_name("type").is_none();
                resources.push(Resource {
                    id: resource.id(),
                    bare,
                    from: resource.start_byte(),
                    to: end,
                    kinds: kinds_of(context, resource),
                });
            }
        });
        resources.truncate(MOST);
        let mut closing = Closing {
            resources,
            entries: Vec::new(),
        };
        closing.entries = (0..graph.blocks.len())
            .map(|block| closing.entry(graph, block))
            .collect();
        closing
    }

    fn mask(&self, node: Node) -> u16 {
        let inside = |resource: &Resource| node.start_byte() >= resource.from && node.end_byte() <= resource.to;
        self.resources
            .iter()
            .enumerate()
            .filter(|(_, resource)| inside(resource))
            .fold(0, |bits, (index, _)| bits | 1 << index)
    }

    fn entry(&self, graph: &Cfg, block: usize) -> u16 {
        let mut at = block;
        for _ in 0..graph.blocks.len() {
            let here = &graph.blocks[at];
            if let Some(first) = here.steps.first() {
                return self.mask(*first);
            }
            match &here.exit {
                Exit::Jump(to) => at = *to,
                Exit::Branch(test, ..) => return self.mask(*test),
                Exit::Any(all) if !all.is_empty() => at = all[0],
                _ => return 0,
            }
        }
        0
    }

    /// The resources a step declares, or is inside of when they name a variable, as bits.
    pub fn opens(&self, step: Node) -> u16 {
        let inside = self.mask(step);
        let opened = |(index, resource): (usize, &Resource)| {
            resource.id == step.id() || (resource.bare && inside & 1 << index != 0)
        };
        self.resources
            .iter()
            .enumerate()
            .filter(|entry| opened(*entry))
            .fold(0, |bits, (index, _)| bits | 1 << index)
    }

    /// The types the declared resources `inside` settle when control goes to `to`, or out of the body on `None`, and
    /// the resources still open after.
    pub fn leave(&self, inside: u16, to: Option<usize>) -> (Vec<usize>, u16) {
        let kept = to.map_or(0, |to| inside & self.entries[to]);
        let left = inside & !kept;
        let kinds = self
            .resources
            .iter()
            .enumerate()
            .filter(|(index, _)| left & 1 << index != 0)
            .flat_map(|(_, resource)| resource.kinds.iter().copied());
        (kinds.collect(), kept)
    }
}
