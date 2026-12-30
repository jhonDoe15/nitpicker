pub(crate) mod effects;
mod expressions;
mod library;
mod order;
mod statements;

use crate::near::keys::{parameter_positions, shape_mode};
use crate::near::tree::{Tree, rebuilt, same_tree};
use expressions::{is_chain_interior, mark_conditions, rewrite_expression, with_conditions};
use order::{OrderContext, canonical_order};
use statements::rewrite_statements;

const MAX_ROUNDS: usize = 8;

pub struct Canonical {
    pub tree: Tree,
    pub original: Tree,
    pub rewritten: bool,
}

/// One round over the tree. A part that stays as it is is not copied, which is most of them.
fn rewrite(node: &Tree, interior: bool, context: &OrderContext) -> Tree {
    let children: Vec<Tree> = node
        .children
        .iter()
        .map(|child| rewrite(child, is_chain_interior(node, child), context))
        .collect();
    let node = with_conditions(node, children);
    if node.is("block") {
        let statements = canonical_order(rewrite_statements(&node.children), context);
        return rebuilt(&node, statements);
    }
    if node.category() == "expression" && !interior {
        rewrite_expression(&node, &context.mode)
    } else {
        node
    }
}

pub fn canonical_tree(original: Tree) -> Canonical {
    let parameters = parameter_positions(&original);
    let context = OrderContext {
        escaping: effects::escaping_names(&original),
        mode: shape_mode(&parameters),
    };
    let start = mark_conditions(&original);
    let mut current = start.clone();
    for _ in 0..MAX_ROUNDS {
        let next = rewrite(&current, false, &context);
        if same_tree(&next, &current) {
            break;
        }
        current = next;
    }
    let rewritten = !same_tree(&current, &start);
    Canonical {
        tree: current,
        original,
        rewritten,
    }
}
