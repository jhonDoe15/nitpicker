//! `arrays/grown-lists.mts`: what `push`, `unshift`, `splice` and a set's `add` put into a list after it was made.
use crate::typescript::rules::queries::chains::next_step;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{defs, is_function_node, member_name};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_lists::references_of;

const GROWING: [&str; 4] = ["add", "push", "splice", "unshift"];
const REMOVED_ONLY: usize = 2;
const REPEATING: [&str; 4] = ["DoWhileStatement", "ForInStatement", "ForStatement", "WhileStatement"];

pub struct Growth<'s> {
    pub added: Vec<Node<'s>>,
    pub unlimited: bool,
}

fn growth_of<'s>(declared: Option<Node<'s>>, identifier: Node<'s>) -> Option<Growth<'s>> {
    let member = outer_of(identifier).parent().filter(|member| member.is("MemberExpression"))?;
    let name = member_name(member).filter(|name| GROWING.contains(&name.as_str()))?;
    let call = next_step(identifier)?;
    let arguments = call.nodes("arguments");
    if name == "splice" && arguments.len() <= REMOVED_ONLY {
        return None;
    }
    let outside: Vec<Node> = declared.map(|declared| declared.ancestors().collect()).unwrap_or_default();
    let around: Vec<Node> = call.ancestors().filter(|ancestor| !outside.contains(ancestor)).collect();
    let spreads = arguments.into_iter().filter(|argument| argument.is("SpreadElement")).filter_map(|spread| spread.node("argument"));
    let loops = around.iter().filter(|ancestor| ancestor.is("ForOfStatement")).filter_map(|found| found.node("right"));
    let unlimited = around.iter().any(|ancestor| REPEATING.contains(&ancestor.kind()) || is_function_node(*ancestor));
    Some(Growth { added: spreads.chain(loops).collect(), unlimited })
}

/// `growthsOf`.
pub fn growths_of<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> Vec<Growth<'s>> {
    let declared = defs(scopes, name).into_iter().next().map(|definition| definition.name);
    references_of(scopes, name).into_iter().filter_map(|reference| growth_of(declared, reference.identifier)).collect()
}
