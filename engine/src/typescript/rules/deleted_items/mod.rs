//! `no-unguarded-deleted-items`: an iteration over a type whose deleted or visibility flag most of the project's
//! iterations over that type skip, that does not skip it.
mod flags;
mod including;
mod index;
mod iterations;

use crate::typescript::rules::Context;
use crate::typescript::rules::program_index::{report_node, root_of};
use crate::typescript::rules::typed::types::Types;
use index::{ByFile, Followed, Index};
use iterations::{Iteration, iterations_in};
use std::sync::Arc;

const RULE: &str = "no-unguarded-deleted-items";

/// The project's index, from the first time a file needs it; `Err` keeps the reason it could not be built.
#[derive(Default)]
struct Store {
    index: Option<Result<Arc<Index>, String>>,
    by_file: ByFile,
}

fn allowed_forms(followed: &Followed) -> String {
    let mut forms = vec![format!("a guard on `{}`", followed.name)];
    if let Some(helper) = &followed.helper {
        forms.push(format!("the helper `{helper}`"));
    }
    if let Some(alias) = &followed.alias {
        forms.push(format!("the type `{alias}`"));
    }
    forms.join(", ")
}

fn message(iteration: &Iteration, type_text: &str, followed: &Followed) -> String {
    format!(
        "This `{}` over `{type_text}` does not skip the items that `{}` marks, which {}% of the iterations over that \
         type in this project do, \
         so deleted items can reach the result. Skip them with {}. An exception fits undo, trash, restore and sync \
         code that reads flagged items on purpose.",
        iteration.kind,
        followed.name,
        followed.share,
        allowed_forms(followed)
    )
}

/// The project's index, built by the first session that needs it; refuses the file when it cannot be built.
fn index_of(types: &mut Types) -> Option<Arc<Index>> {
    let Store { index, mut by_file } = types.take_store();
    let built = index.unwrap_or_else(|| {
        let index = types.common(0, |types| index::build(types, &mut by_file));
        types.refused.clone().map_or(Ok(index), Err)
    });
    types.put_store(Store {
        index: Some(built.clone()),
        by_file,
    });
    built.map_err(|reason| types.refuse(&reason)).ok()
}

fn findings(types: &mut Types, path: &str) -> Vec<(Iteration, String)> {
    let known: Option<Vec<Iteration>> = {
        let store: Store = types.take_store();
        let is_built = store.index.as_ref().is_some_and(Result::is_ok);
        let found = store.by_file.get(path).filter(|_| is_built).cloned();
        types.put_store(store);
        found
    };
    let iterations = if let Some(iterations) = known {
        iterations
    } else {
        let Some(root) = root_of(types, path) else {
            return Vec::new();
        };
        iterations_in(types, &root)
    };
    let mut found = Vec::new();
    for iteration in iterations.into_iter().filter(|iteration| !iteration.guarded) {
        let index = index_of(types).filter(|index| !index.is_intended(&iteration.node));
        let Some(followed) = index.and_then(|index| index.followed(types, &iteration.flag.key)) else {
            continue;
        };
        let type_text = types.type_text(&iteration.element);
        let text = message(&iteration, &type_text, &followed);
        found.push((iteration, text));
    }
    found
}

pub fn check(context: &mut Context) {
    let Some(types) = context.types else { return };
    let mut types = types.borrow_mut();
    let path = types.file().to_string();
    let found = findings(&mut types, &path);
    if types.refused.is_some() {
        return;
    }
    drop(types);
    for (iteration, text) in found {
        report_node(context, RULE, &iteration.node, text);
    }
}
