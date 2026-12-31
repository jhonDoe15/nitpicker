//! CommonJS exports: what `require('./cart').total` stands for when `cart.js` ends in `module.exports = { total }`.
use super::annotations::is_script;
use super::syntax::{T, accessed_name, expression, is_access, is_named, is_plain_assignment};
use super::{At, Cx, Found};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as K;

fn is_module_exports(t: T, node: u32) -> bool {
    is_access(t.kind(node))
        && accessed_name(t, node).as_deref() == Some("exports")
        && expression(t, node).is_some_and(|object| is_named(t, object, "module"))
}

/// Whether the object is `module.exports` as a list of names only, which exports each of them.
fn lists_exports(t: T, object: u32) -> bool {
    t.listed(object, "properties")
        .into_iter()
        .all(|property| t.kind(property) == K::SHORTHAND_PROPERTY_ASSIGNMENT)
        && t.parent(object)
            .and_then(|assignment| t.child(assignment, "left"))
            .is_some_and(|target| is_plain_assignment(t, target) && is_module_exports(t, target))
}

/// The name in such a list that declares the symbol.
pub fn exported_shorthand(cx: &mut Cx, symbol: Option<&Symbol>) -> Found<Option<At>> {
    let Some(handle) = symbol.and_then(|symbol| symbol.value_declaration.as_deref()) else {
        return Ok(None);
    };
    let is_shorthand = |handle: &str| {
        parse_handle(handle).is_some_and(|(_, kind, path)| kind == K::SHORTHAND_PROPERTY_ASSIGNMENT && is_script(path))
    };
    if !is_shorthand(handle) {
        return Ok(None);
    }
    let declaration = cx.at(handle)?;
    let table = cx.table(declaration.file);
    let object = table.parent(declaration.node);
    Ok(object
        .filter(|object| lists_exports(&table, *object))
        .map(|_| declaration))
}
