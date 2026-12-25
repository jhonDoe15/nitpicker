//! `no-unguarded-deleted-items`: an iteration over a type whose deleted or visibility flag most of the project's
//! iterations over that type skip, that does not skip it.
mod flags;
mod including;
mod index;
mod iterations;

use crate::typescript::rules::Context;
use crate::typescript::rules::program_index::{report_node, root_of};
use crate::typescript::rules::typed::types::Types;
use index::{Followed, Index};
use iterations::{Iteration, iterations_in};

const RULE: &str = "no-unguarded-deleted-items";

/// The project's index, built the first time a file needs it; `Err` keeps the reason it could not be built.
#[derive(Default)]
struct Store(Option<Result<Index, String>>);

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
        "This `{}` over `{type_text}` does not skip the items that `{}` marks, which {}% of the iterations over that type in this project do, \
         so deleted items can reach the result. Skip them with {}. An exception fits undo, trash, restore and sync code that reads flagged \
         items on purpose.",
        iteration.kind,
        followed.name,
        followed.share,
        allowed_forms(followed)
    )
}

/// Runs `visit` with the project's index, building it first; refuses the file when it cannot be built.
fn with_index<T>(types: &mut Types, visit: impl FnOnce(&mut Types, &mut Index) -> T) -> Option<T> {
    let Store(stored) = types.take_store();
    let mut built = stored.unwrap_or_else(|| {
        let index = index::build(types);
        types.refused.clone().map_or(Ok(index), Err)
    });
    let result = match &mut built {
        Ok(index) => Some(visit(types, index)),
        Err(reason) => {
            types.refuse(&reason.clone());
            None
        }
    };
    types.put_store(Store(Some(built)));
    result
}

fn findings(types: &mut Types, path: &str) -> Vec<(Iteration, String)> {
    let known: Option<Vec<Iteration>> = {
        let Store(stored) = types.take_store();
        let found = stored
            .as_ref()
            .and_then(|built| built.as_ref().ok())
            .and_then(|index| index.by_file.get(path).cloned());
        types.put_store(Store(stored));
        found
    };
    let iterations = match known {
        Some(iterations) => iterations,
        None => {
            let Some(root) = root_of(types, path) else {
                return Vec::new();
            };
            iterations_in(types, &root)
        }
    };
    let mut found = Vec::new();
    for iteration in iterations.into_iter().filter(|iteration| !iteration.guarded) {
        let followed = with_index(types, |types, index| {
            if index.is_intended(&iteration.node) {
                None
            } else {
                index.followed(types, &iteration.flag.key)
            }
        });
        let Some(followed) = followed.flatten() else { continue };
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
