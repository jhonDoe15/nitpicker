//! The suggestions of the fan-out rules (`fixes/concurrency/`, `fixes/reactive/`): at most eight calls at once, by
//! `pMap`, by a `pLimit` limiter, or by the limit an operator takes.
mod deadline;
mod limit_wrap;
mod packages;
pub mod reactive;
mod shape;

use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{
    adding_property, appending_argument, has_comment_in, is_plain_object, key_name, text_of,
};
use crate::typescript::rules::support::nodes::{enclosing_function, is_identifier};
use crate::typescript::rules::support::view::Node;
use deadline::is_under_deadline;
pub use limit_wrap::limit_wrap_fix;
use packages::{Dependency, importing_dependency};
use shape::{is_stable_receiver, map_shape, may_be_sparse, takes_only_the_item};

const FAN_OUT_LIMIT: usize = 8;
const OPTION: &str = "concurrency";
const P_MAP: Dependency = Dependency {
    module: "p-map",
    local: "pMap",
    esm_only_from: 5,
};

fn runs_in_async_code(call: Node) -> bool {
    match enclosing_function(call) {
        Some(function) => function.flag("async"),
        None => call.parent().is_some_and(|parent| parent.is("AwaitExpression")),
    }
}

/// `mapToPMapFix`: `Promise.all(list.map(load))` becomes `pMap(list, load, { concurrency: 8 })`.
pub fn map_to_p_map_fix<'v>(context: &Context<'_, 'v>, call: Node<'v>) -> Option<Vec<Edit>> {
    let (_, scopes) = context.estree?;
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let shape = map_shape(call)?;
    let receiver = shape.receiver;
    if has_comment_in(context, call.start(), call.end())
        || !runs_in_async_code(call)
        || may_be_sparse(receiver)
        || !is_stable_receiver(scopes, &shape)
        || !takes_only_the_item(&env, shape.callback)
        || is_under_deadline(context, call)
    {
        return None;
    }
    let (local, mut edits) = importing_dependency(context, call, &P_MAP)?;
    if !scopes.ask(|types| types.has_plain_items(receiver.start(), receiver.end())) {
        return None;
    }
    let (list, callback) = (text_of(context, receiver), text_of(context, shape.callback));
    let text = format!("{local}({list}, {callback}, {{ {OPTION}: {FAN_OUT_LIMIT} }})");
    edits.push(Edit::replace(call.start(), call.end(), text));
    Some(edits)
}

fn limiting_options(context: &Context, options: Node) -> Option<Edit> {
    let existing = options
        .nodes("properties")
        .into_iter()
        .find(|property| key_name(*property).as_deref() == Some(OPTION));
    let Some(existing) = existing else {
        return adding_property(context, options, &format!("{OPTION}: {FAN_OUT_LIMIT}"));
    };
    let value = existing
        .node("value")
        .filter(|value| is_identifier(Some(*value), "Infinity"))?;
    (!has_comment_in(context, existing.start(), existing.end()))
        .then(|| Edit::replace(value.start(), value.end(), FAN_OUT_LIMIT.to_string()))
}

/// `pMapFix`: the `concurrency` option of a `pMap` call without one.
pub fn p_map_fix(context: &Context, call: Node) -> Option<Edit> {
    let arguments = call.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    match arguments.as_slice() {
        [_, _] => appending_argument(context, call, &format!("{{ {OPTION}: {FAN_OUT_LIMIT} }}")),
        [_, _, options] if is_plain_object(Some(*options)) => limiting_options(context, *options),
        _ => None,
    }
}
