//! The fixes and suggestions of the value collection rules as the plugin offers them without type information, the
//! way the lint replay runs the rules: every proof that asks the type checker answers no there, so the fixes that
//! need one (`find` to `some`, `map(...).flat()` to `flatMap`, the length check, the `Map` and `reduce`
//! suggestions) are never offered and are not ported.
pub mod copies;
pub mod promises;
pub mod sets;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::fixes::edits::is_declared;
use crate::typescript::rules::support::view::Node;

/// `isGlobalName`: no declaration in scope at the node defines the name.
pub fn is_global_name(context: &Context, node: Node, name: &str) -> bool {
    let Some((_, scopes)) = context.estree else { return false };
    !is_declared(scopes, node, name)
}

/// `fixable`: the report's fix, when there is one.
pub fn fixing(edits: Option<Vec<Edit>>) -> Fixes {
    Fixes::fix(edits.unwrap_or_default())
}

/// `suggestible`: one suggestion with no `data`, when there is one.
pub fn suggesting(message_id: &str, edits: Option<Vec<Edit>>) -> Fixes {
    let suggest = edits.map(|edits| vec![Suggestion { message_id: message_id.to_string(), data: Vec::new(), edits }]).unwrap_or_default();
    Fixes { fix: Vec::new(), suggest }
}
