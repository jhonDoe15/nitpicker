//! Whether every way through a method to a write passes a test first. Another way meets the code before the write,
//! and SpotBugs then no longer counts the test.
use super::Code;
use crate::java::flow::cfg::{self, Cfg, Exit};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

/// The code of a method as blocks, or nothing for code outside a method body.
pub struct Ways<'t>(Option<Cfg<'t>>);

fn next(graph: &Cfg, block: usize) -> Vec<usize> {
    match &graph.blocks[block].exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![*to],
        Exit::Branch(_, yes, no) => vec![*yes, *no],
        Exit::Any(all) => all.clone(),
    }
}

impl<'t> Ways<'t> {
    pub fn of(code: &Code<'_, 't>) -> Self {
        let member = code.method.member;
        let declared = matches!(member.kind(), "method_declaration" | "constructor_declaration");
        let body = member.child_by_field_name("body").filter(|_| declared);
        Ways(body.map(|body| cfg::build_with(code.context.file, body, &|_| Vec::new(), true)))
    }

    /// Whether the test comes before the write on every way that reaches it.
    pub fn pass(&self, test: Node, write: Node) -> bool {
        let Some(graph) = &self.0 else { return true };
        let tests = |block: usize| match &graph.blocks[block].exit {
            Exit::Branch(node, ..) => unwrap(*node).id() == test.id(),
            _ => false,
        };
        let mut seen = vec![false; graph.blocks.len()];
        let mut pending = vec![0];
        while let Some(block) = pending.pop() {
            if std::mem::replace(&mut seen[block], true) {
                continue;
            }
            if graph.blocks[block].steps.iter().any(|step| step.id() == write.id()) {
                return false;
            }
            if !tests(block) {
                pending.extend(next(graph, block));
            }
        }
        true
    }
}
