//! `freeName` (`fixes/edits/names.mts`): a name for a declaration a fix adds.
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::nodes::{declares_lexically, is_mapped_key};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAX_SUFFIX: usize = 50;
const SCOPE_BLOCKS: [&str; 13] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ClassDeclaration",
    "ClassExpression",
    "BlockStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "CatchClause",
    "SwitchStatement",
    "StaticBlock",
    "Program",
];
const LOOP_HEADS: [&str; 3] = ["ForStatement", "ForInStatement", "ForOfStatement"];

/// `getScope(node).block`: the node itself or the innermost node around it that holds a scope.
fn scope_block(node: Node) -> Option<Node> {
    std::iter::once(node).chain(node.ancestors()).find(|candidate| {
        let function_body = candidate.is("BlockStatement")
            && candidate
                .parent()
                .is_some_and(|parent| parent.node("body") == Some(*candidate) && is_function(parent));
        SCOPE_BLOCKS.contains(&candidate.kind())
            && !function_body
            && (!LOOP_HEADS.contains(&candidate.kind()) || declares_lexically(*candidate))
    })
}

fn declared_below(scopes: &Scopes, block: Node, name: &str) -> bool {
    std::iter::once(block).chain(block.subtree()).any(|node| {
        node.is("Identifier")
            && node.name().is_some_and(|found| found == name)
            && (is_mapped_key(node)
                || scopes
                    .variable_named(node)
                    .is_some_and(|symbol| scopes.defs(symbol).iter().any(|definition| definition.name == node)))
    })
}

fn is_taken(scopes: &Scopes, sites: &[Node], name: &str) -> bool {
    sites.iter().any(|site| scopes.find_by_name(name, *site).is_some()) || !scopes.through(name).is_empty()
}

/// `base`, or `base2` and on, that no scope at the sites sees and no scope at or under `within` declares.
pub fn free_name(scopes: &Scopes, sites: &[Node], within: Node, base: &str) -> Option<String> {
    let block = scope_block(within)?;
    (0..MAX_SUFFIX)
        .map(|index| {
            if index == 0 {
                base.to_string()
            } else {
                format!("{base}{}", index + 1)
            }
        })
        .find(|name| !(is_taken(scopes, sites, name) || declared_below(scopes, block, name)))
}
