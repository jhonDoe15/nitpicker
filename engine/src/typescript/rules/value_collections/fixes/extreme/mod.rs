//! `extremeFix` (`extreme-fix.mts`): a sort of an array of its own that only gives its first or last item becomes one
//! `reduce` pass, where the code already takes `undefined` for an empty list.
mod comparators;
mod form;

use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{called_member, member_name};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use comparators::{Comparator, comparator_of};
use form::{ExtremeForm, extreme_form, has_optional_continuation};

const FRESH_METHODS: &[&str] = &[
    "concat",
    "filter",
    "flat",
    "flatMap",
    "map",
    "slice",
    "split",
    "toReversed",
    "toSorted",
    "toSpliced",
    "with",
];
const SOURCES: &[&str] = &["ArrayExpression", "CallExpression", "Identifier", "MemberExpression"];

fn is_fresh_static(owner: Option<&str>, name: &str) -> bool {
    match owner {
        Some("Object") => matches!(name, "entries" | "keys" | "values"),
        Some("Array") => matches!(name, "from" | "of"),
        _ => false,
    }
}

fn has_array_type(context: &Context, node: Node) -> bool {
    context
        .estree
        .is_some_and(|(_, scopes)| scopes.ask(|types| types.holds_only_arrays(node.start(), node.end())) == Some(true))
}

/// `isFresh`: a list the expression itself makes, so sorting it in place changes nothing else.
fn is_fresh(context: &Context, source: Node) -> bool {
    if source.is("ArrayExpression") {
        return true;
    }
    let callee = source
        .is("CallExpression")
        .then(|| source.node("callee"))
        .flatten()
        .filter(|callee| callee.is("MemberExpression"));
    let Some((object, name)) = callee.and_then(|callee| Some((callee.node("object")?, member_name(callee)?))) else {
        return false;
    };
    if name == "split" {
        return context
            .estree
            .is_some_and(|(_, scopes)| scopes.ask(|types| types.is_string_like_at((object.start(), object.end()))));
    }
    if FRESH_METHODS.contains(&name.as_str()) {
        return has_array_type(context, object);
    }
    let owner = object.is("Identifier").then(|| name_of(Some(object))).flatten();
    is_fresh_static(owner.as_deref(), &name)
}

fn orders_own_array(context: &Context, member: Node, source: Node) -> bool {
    let method = member_name(member);
    let sorts =
        method.as_deref() == Some("toSorted") || (method.as_deref() == Some("sort") && is_fresh(context, source));
    SOURCES.contains(&source.kind())
        && !member.flag("optional")
        && sorts
        && context
            .estree
            .is_some_and(|(_, scopes)| scopes.ask(|types| types.holds_no_tuples((source.start(), source.end()))))
}

/// `keepsUndefinedOut`: the code already expects that there is no item.
fn takes_undefined(context: &Context, form: &ExtremeForm) -> bool {
    let target = form
        .destructured
        .as_ref()
        .map_or(form.replaced, |destructured| destructured.element);
    has_optional_continuation(form.replaced)
        || context
            .estree
            .is_some_and(|(_, scopes)| scopes.ask(|types| types.can_be_undefined_at((target.start(), target.end()))))
}

fn reduce_text(source: &str, item: &str, last: bool, comparator: &Comparator) -> String {
    let Comparator { candidate, best, less } = comparator;
    let choice = if last {
        format!("{best} !== undefined && {less} ? {best} : {candidate}")
    } else {
        format!("{best} === undefined || {less} ? {candidate} : {best}")
    };
    format!("{source}.reduce<{item} | undefined>(({best}, {candidate}) => ({choice}), undefined)")
}

pub fn extreme_fix<'v>(context: &Context<'_, 'v>, call: Node<'v>) -> Option<Vec<Edit>> {
    let (_, scopes) = context.estree?;
    let form = extreme_form(call)?;
    let member = called_member(call)?;
    let source = member.node("object")?;
    let arguments = call.nodes("arguments");
    let whole = form
        .destructured
        .as_ref()
        .map_or(form.replaced, |destructured| destructured.declarator);
    if arguments.len() > 1 || has_comment_in(context, whole.start(), whole.end()) {
        return None;
    }
    comparator_of(context, arguments.first().copied(), true)?;
    if !orders_own_array(context, member, source) {
        return None;
    }
    let (item, is_text) = scopes
        .ask(|types| types.present_item((source.start(), source.end()), (call.start(), call.end())))
        .filter(|(text, _)| !text.contains("=>"))?;
    let comparator = comparator_of(context, arguments.first().copied(), is_text)?;
    if !takes_undefined(context, &form) {
        return None;
    }
    let text = reduce_text(text_of(context, source), &item, form.last, &comparator);
    let mut edits = vec![Edit::replace(form.replaced.start(), form.replaced.end(), text)];
    if let Some(destructured) = &form.destructured {
        let (pattern, name) = (destructured.pattern, name_of(Some(destructured.element))?);
        edits.insert(0, Edit::replace(pattern.start(), pattern.end(), name));
    }
    Some(edits)
}
