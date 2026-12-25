//! The fix of a `reduce` that spreads its accumulator, and the `pushOntoArray` suggestion for a loop
//! (`fixes/collections/loops/loop-push-fix.mts`).
use super::messages::Kind;
use super::{Rewritten, Site};
use crate::typescript::rules::Context;
use crate::typescript::rules::collections::fixes::loop_plan::{Rewrite, Write, is_pushable, loop_plan, spread_write};
use crate::typescript::rules::collections::fixes::reduce::{Facts, expression_text};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

/// A write that appends every item of one array pushes them one by one.
fn push_each(facts: Option<Facts>, write: &Write, items: Node, name: &str) -> Option<String> {
    let facts = facts?;
    let item = facts.free_name(write.statement)?;
    let arrays = facts.types.borrow_mut().holds_only_arrays(items.start(), items.end());
    (arrays == Some(true)).then(|| {
        let list = expression_text(facts.context, items);
        format!("for (const {item} of {list}) {name}.push({item});")
    })
}

/// `spreadStatement`: what stands for `name = [...name, a, b];`.
fn push_statement(context: &Context, scopes: &Scopes, write: &Write, name: &str) -> Option<String> {
    if let [only] = write.tail.as_slice()
        && only.is("SpreadElement")
    {
        let facts = scopes.types().map(|types| Facts { context, scopes, types });
        return push_each(facts, write, only.node("argument")?, name);
    }
    if write.tail.iter().any(|element| element.is("SpreadElement")) {
        return None;
    }
    let texts: Vec<String> = write
        .tail
        .iter()
        .map(|element| expression_text(context, *element))
        .collect();
    Some(format!("{name}.push({});", texts.join(", ")))
}

fn push_fix(context: &Context, scopes: &Scopes, symbol: SymbolId) -> Option<Vec<Edit>> {
    let rewrite = Rewrite {
        parse: &spread_write,
        pushable: &|id| is_pushable(scopes.types(), id),
    };
    loop_plan((context, scopes), symbol, &rewrite, |write, name| {
        push_statement(context, scopes, write, name)
    })
}

fn reduce_fix<'s>(context: &Context, scopes: &Scopes<'_, 's>, callback: Node<'s>, kind: Kind) -> Option<Edit> {
    let types = scopes.types()?;
    let facts = Facts { context, scopes, types };
    match kind {
        Kind::ReduceObject => facts.reduce_object_fix(callback),
        Kind::ReduceArray => facts.reduce_array_fix(callback),
        _ => None,
    }
}

pub fn fixes_of<'s>(context: &Context, scopes: &Scopes<'_, 's>, site: &Site<'s>, in_domain: bool) -> Fixes {
    match site.rewrite {
        Some(Rewritten::Reduce(callback)) => {
            Fixes::fix(reduce_fix(context, scopes, callback, site.kind).into_iter().collect())
        }
        Some(Rewritten::Loop(symbol)) if site.kind == Kind::LoopArray && !in_domain => {
            Fixes::suggesting("pushOntoArray", push_fix(context, scopes, symbol))
        }
        _ => Fixes::default(),
    }
}
