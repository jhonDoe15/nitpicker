//! Rules about work repeated per item or per pass: the `repeated-work` rules of the ESLint plugin. Shared here: the
//! `unwrapped` of `syntax-views.mts`, the parts of `loop-invariance.mts` that `repeated_runs` leaves out, and a walk
//! that visits the code under a node in the order of the JS `someNode`.
pub mod calls;
pub mod exits;
pub mod files;
pub mod globs;
pub mod lookups;
pub mod pairs;
pub mod per_item;
pub mod scans;
pub mod visited_walks;

use crate::typescript::rules::repeated_runs::{member_chain, some_node};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const NULLISH_WRAPPERS: &[&str] = &["ChainExpression", "TSNonNullExpression", "TSAsExpression"];
const MEMO_READS: &[&str] = &["get", "has"];

/// `unwrapped` of `syntax-views.mts`: under optional chains, `!` and `as`.
pub fn plain(node: Node) -> Node {
    unwrap(node, NULLISH_WRAPPERS)
}

/// The source text of a node.
pub fn text_of<'t>(text: &'t str, node: Node) -> &'t str {
    &text[node.start() as usize..node.end() as usize]
}

/// `variableNamed(...)?.defs[0]`.
pub fn first_def<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Def<'s>> {
    defs(scopes, identifier).into_iter().next()
}

/// A name with no variable that has a definition: a global.
pub fn is_global(scopes: &Scopes, identifier: Node) -> bool {
    defs(scopes, identifier).is_empty()
}

/// The declarator of a `const` declaration.
pub fn is_const_declarator(node: Node) -> bool {
    node.is("VariableDeclarator")
        && node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const")
}

fn is_name_slot(node: Node, child: Node) -> bool {
    let plain = !node.flag("computed");
    (plain && node.is("MemberExpression") && node.node("property") == Some(child))
        || (plain && node.is("Property") && node.node("key") == Some(child) && node.node("value") != Some(child))
}

/// The nodes `someNode` visits under a node, in its order: parents first, children in key order.
pub fn code_nodes(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        found.push(current);
        let children: Vec<Node> = current
            .children()
            .into_iter()
            .filter(|child| !is_name_slot(current, *child))
            .collect();
        pending.extend(children.into_iter().rev());
    }
    found
}

/// `readsName`: an identifier of the name somewhere under the node.
pub fn reads_name(node: Node, name: &str) -> bool {
    some_node(node, &mut |child| {
        child.is("Identifier") && child.name().as_deref() == Some(name)
    })
}

fn is_fixed_name(scopes: &Scopes, node: Node, unbound: bool) -> bool {
    let found = defs(scopes, node);
    let Some(definition) = found.first() else {
        return unbound || node.name().as_deref() == Some("undefined");
    };
    let fixed = definition.kind == DefKind::Parameter
        || (definition.kind == DefKind::Variable && is_const_declarator(definition.node));
    let symbol = crate::typescript::rules::security_values::variable_of(scopes, node);
    let names: Vec<Node> = found.iter().map(|definition| definition.name).collect();
    fixed
        && symbol.is_none_or(|symbol| {
            scopes
                .references(symbol)
                .iter()
                .all(|reference| names.contains(&reference.identifier) || !reference.write)
        })
}

/// `readsOnlyFixed`: no member read, no `this`, and only names that never change.
pub fn reads_only_fixed(scopes: &Scopes, expression: Node, unbound: bool) -> bool {
    !some_node(expression, &mut |node| {
        node.is("MemberExpression")
            || node.is("ThisExpression")
            || (node.is("Identifier") && !is_fixed_name(scopes, node, unbound))
    })
}

/// `readsMemo`: a `get` or `has` call under the body with an argument the test accepts.
pub fn reads_memo(body: Node, keyed: &mut dyn FnMut(Node) -> bool) -> bool {
    some_node(body, &mut |node| {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
        let property = callee
            .and_then(|callee| callee.node("property"))
            .filter(|property| property.is("Identifier"));
        property.is_some_and(|property| MEMO_READS.contains(&property.name().unwrap_or_default().as_ref()))
            && node.nodes("arguments").into_iter().any(&mut *keyed)
    })
}

/// `pathRoot`: the root of the member reads of a node.
pub fn path_root(node: Node) -> Node {
    *member_chain(node).last().expect("chain")
}
