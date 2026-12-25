//! `existenceFix`: the suggestion an existence finding offers, `selectOneField` for a Prisma `findFirst` or
//! `findUnique` (select one scalar field of the row), else `useExists` for a TypeORM finder or count.
mod exists;
mod tests;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{
    adding_property, appending_argument, has_comment_in, is_plain_object, key_name,
};
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::rows::PRISMA;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

const BLOCKING_KEYS: [&str; 6] = [
    "select",
    "include",
    "omit",
    "relationLoadStrategy",
    "rejectOnNotFound",
    "distinct",
];

/// An awaited query that only tests whether a row exists, and the one place that reads its result.
#[derive(Clone, Copy)]
pub struct Existence<'v> {
    pub awaited: Node<'v>,
    pub site: Node<'v>,
}

pub(super) fn method_of(call: Node) -> Option<(Node, String)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let name = callee
        .node("property")
        .filter(|property| property.is("Identifier"))?
        .name()?
        .into_owned();
    Some((callee, name))
}

fn select_plan(context: &Context, call: Node, text: &str, allow_empty: bool) -> Option<Edit> {
    let arguments = call.list("arguments");
    if arguments.len() > 1 {
        return None;
    }
    let Some(options) = arguments.first().copied().flatten() else {
        let fits = allow_empty && !has_comment_in(context, call.start(), call.end());
        return fits
            .then(|| appending_argument(context, call, &format!("{{ {text} }}")))
            .flatten();
    };
    let blocked = !is_plain_object(Some(options))
        || options
            .nodes("properties")
            .into_iter()
            .any(|property| BLOCKING_KEYS.contains(&key_name(property).unwrap_or_default().as_str()));
    if blocked {
        None
    } else {
        adding_property(context, options, text)
    }
}

fn prisma_select(context: &Context, types: &RefCell<Types>, call: Node, awaited: Node) -> Option<(String, Edit)> {
    let allow_empty = match method_of(call)?.1.as_str() {
        "findFirst" => true,
        "findUnique" => false,
        _ => return None,
    };
    if types.borrow_mut().callee_family(call.start(), call.end()) != Some(PRISMA) {
        return None;
    }
    let field = types.borrow_mut().row_field(awaited.start(), awaited.end())?;
    let edit = select_plan(context, call, &format!("select: {{ {field}: true }}"), allow_empty)?;
    Some((field, edit))
}

/// The suggestion of an existence finding, nothing when no rewrite fits.
pub fn existence_fix(context: &Context, types: &RefCell<Types>, existence: Existence, call: Node) -> Fixes {
    if !call.is("CallExpression") {
        return Fixes::default();
    }
    let suggestion = match prisma_select(context, types, call, existence.awaited) {
        Some((field, edit)) => Some(Suggestion {
            message_id: "selectOneField".into(),
            data: Some(vec![("field".into(), field)]),
            edits: vec![edit],
        }),
        None => exists::typeorm_exists(context, types, existence, call).map(|edits| Suggestion {
            message_id: "useExists".into(),
            data: Some(Vec::new()),
            edits,
        }),
    };
    Fixes {
        fix: Vec::new(),
        suggest: suggestion.into_iter().collect(),
    }
}
