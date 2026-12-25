//! `extremeForm` (`extreme-form.mts`): how the code takes the first or last item of the sorted list.
use crate::typescript::rules::repeated_runs::{member_name, outer_of, unwrapped};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::number_value;

/// `const [first] = ...`: the declarator, its pattern and the one name in it.
pub struct Destructured<'v> {
    pub declarator: Node<'v>,
    pub pattern: Node<'v>,
    pub element: Node<'v>,
}

pub struct ExtremeForm<'v> {
    pub last: bool,
    pub replaced: Node<'v>,
    pub destructured: Option<Destructured<'v>>,
}

fn takes_last(call: Node) -> bool {
    let name = call.node("callee").map(unwrapped).and_then(member_name);
    match name.as_deref() {
        Some("pop") => true,
        Some("at") => number_value(call.list("arguments").first().copied().flatten()) == Some(-1.0),
        _ => false,
    }
}

fn member_form(member: Node) -> Option<ExtremeForm> {
    if member.flag("optional") {
        return None;
    }
    let (last, replaced) = if member.flag("computed") {
        (false, member)
    } else {
        let call = member
            .parent()
            .filter(|call| call.is("CallExpression") && !call.flag("optional"))?;
        (takes_last(call), call)
    };
    Some(ExtremeForm {
        last,
        replaced,
        destructured: None,
    })
}

fn destructuring_form<'v>(call: Node<'v>, declarator: Node<'v>) -> Option<ExtremeForm<'v>> {
    let pattern = declarator
        .is("VariableDeclarator")
        .then(|| declarator.node("id"))
        .flatten()
        .filter(|id| id.is("ArrayPattern") && id.node("typeAnnotation").is_none())?;
    let element = pattern
        .list("elements")
        .first()
        .copied()
        .flatten()
        .filter(|element| element.is("Identifier"))?;
    Some(ExtremeForm {
        last: false,
        replaced: call,
        destructured: Some(Destructured {
            declarator,
            pattern,
            element,
        }),
    })
}

pub fn extreme_form(call: Node) -> Option<ExtremeForm> {
    if outer_of(call) != call || call.flag("optional") {
        return None;
    }
    let parent = call.parent()?;
    if parent.is("MemberExpression") {
        member_form(parent)
    } else {
        destructuring_form(call, parent)
    }
}

/// `hasOptionalContinuation`: the item taken is read on with `?.`.
pub fn has_optional_continuation(node: Node) -> bool {
    node.parent().is_some_and(|next| {
        next.is("MemberExpression") && next.flag("optional") && next.node("object").map(unwrapped) == Some(node)
    })
}
