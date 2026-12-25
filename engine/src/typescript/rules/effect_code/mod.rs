//! The Effect rules: code that hand-rolls what the Effect library gives (`_tag` tests and literals, ternary chains,
//! service constructors called directly). They act only where the plugin finds the `effect` library for the file,
//! which it passes as the `effect` setting of each rule.
mod prefer_match;
mod service_imports;
mod tagged_construction;
mod tags;

use super::Rule;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub const RULES: &[(&str, Rule)] = &[
    ("effect-no-manual-error-tag", tags::no_manual_error_tag),
    ("effect-no-manual-tag-comparison", tags::no_manual_tag_comparison),
    ("effect-no-manual-tagged-construction", tagged_construction::check),
    ("effect-no-service-constructor-imports", service_imports::check),
    ("effect-prefer-match", prefer_match::check),
];

fn uses_effect(context: &Context, rule: &str) -> bool {
    context.setting(&format!("{rule}.effect")) == Some("true")
}

/// The ESTree view of a file whose rule acts, when the plugin found the `effect` library for it.
fn effect_program<'s>(context: &Context<'_, 's>, rule: &str) -> Option<Node<'s>> {
    let (view, _) = context.estree?;
    uses_effect(context, rule).then(|| view.program())
}

/// `staticCallee`: `owner.method(...)` with both plain identifiers.
fn static_callee<'v>(call: Node<'v>) -> Option<(Cow<'v, str>, Cow<'v, str>)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    Some((object.name()?, property.name()?))
}

/// `isTagRead`: `value._tag`.
fn is_tag_read(node: Node) -> bool {
    node.is("MemberExpression")
        && !node.flag("computed")
        && node
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("_tag"))
}
