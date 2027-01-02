//! Which jumps javac leaves out: one to the code right after it, and the one back to the start of a loop whose body
//! does not run to its end.
use super::super::Context;
use super::super::classes::lines::statement_start;
use super::super::dead::slots::completes;
use super::super::folds::fixed;
use super::size::Size;
use crate::engine::source::{children, parent, walk};
use tree_sitter::Node;

fn last(node: Node) -> bool {
    std::iter::successors(node.next_named_sibling(), Node::next_named_sibling)
        .all(|after| after.kind().ends_with("comment"))
}

/// Whether a `finally` holds statements.
pub(super) fn runs(finally: Node) -> bool {
    finally.named_child(0).is_some_and(|block| {
        block
            .named_children(&mut block.walk())
            .any(|part| !part.kind().ends_with("comment"))
    })
}

/// Whether a loop's body holds a `continue`; those of loops inside it count too.
fn continues(body: Node) -> bool {
    let mut found = false;
    walk(body, |node| found |= node.kind() == "continue_statement");
    found
}

/// Whether a loop jumps back to its start from the end of its body.
pub(super) fn goes_round(looping: Node) -> bool {
    let body = looping.child_by_field_name("body");
    body.is_none_or(|body| completes(body) || continues(body))
}

impl<'t> Size<'_, '_, 't> {
    /// The bytes of a loop's condition. After the body of a `do` that does not run to its end there is none.
    pub(super) fn looped(&self, looping: Node<'t>, condition: Node<'t>) -> usize {
        match (looping.kind(), fixed(self.context, Some(condition))) {
            ("do_statement", _) if !goes_round(looping) => 0,
            ("do_statement", Some(again)) => 3 * usize::from(again),
            _ => self.condition(condition),
        }
    }

    /// Whether a `break` ends the code of the statement it leaves.
    pub(super) fn falls_out(&self, jump: Node) -> bool {
        let label = jump.named_child(0).map(|label| self.context.text(label));
        let mut at = jump;
        while let Some(holder) = parent(at) {
            match holder.kind() {
                "block" if last(at) => at = holder,
                "labeled_statement" => {
                    let named = holder.named_child(0).map(|name| self.context.text(name));
                    return label.is_some() && named == label;
                }
                "while_statement" | "for_statement" | "do_statement" => {
                    return label.is_none() && !goes_round(holder) && holder.child_by_field_name("update").is_none();
                }
                _ => return false,
            }
        }
        false
    }
}

/// Whether a block compiles to no code, which leaves a try-with-resources with no handler of its own.
pub(super) fn makes_nothing(context: &Context, body: Node) -> bool {
    children(body)
        .into_iter()
        .all(|part| !part.is_named() || part.kind().ends_with("comment") || statement_start(context, part).is_none())
}
