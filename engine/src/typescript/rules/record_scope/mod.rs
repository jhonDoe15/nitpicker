//! `no-unscoped-record-access`: a query that takes a record's id from the request but leaves out the owner field
//! that most of the project's queries on the same model carry.
pub mod ownership;
mod requests;
pub mod sites;

use crate::typescript::rules::Context;
use crate::typescript::rules::program_index::{report_node, root_of};
use ownership::{enclosing_function, has_ownership_check, is_exempt_context};
use requests::is_from_request;
use sites::{Index, Site, field_key, is_id_field, sites_in};

const RULE: &str = "no-unscoped-record-access";

/// The project's index, built the first time a file asks for it; `Err` keeps the reason it could not be built.
#[derive(Default)]
struct Store(Option<Result<std::rc::Rc<Index>, String>>);

fn message(site: &Site, id: &str, missing: &[(String, u32)]) -> String {
    let fields = missing
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join("`, `");
    let share = missing.iter().map(|(_, share)| *share).min().unwrap_or_default();
    format!(
        "This query on `{}` takes `{id}` from the request but its filter has no `{fields}`, which {share}% of the \
         project's queries on it carry, \
         so a caller who knows or guesses an id reaches another owner's record. Add the field from the authenticated \
         caller to the filter, or \
         check the record's owner or the caller's access before using it. An exception fits admin and internal code that reads across \
         owners on purpose.",
        site.label
    )
}

fn index(types: &mut crate::typescript::rules::typed::types::Types) -> Option<std::rc::Rc<Index>> {
    let Store(stored) = types.take_store();
    let built = stored.unwrap_or_else(|| {
        let index = sites::build(types);
        match types.refused.clone() {
            Some(reason) => Err(reason),
            None => Ok(std::rc::Rc::new(index)),
        }
    });
    types.put_store(Store(Some(built.clone())));
    match built {
        Ok(index) => Some(index),
        Err(reason) => {
            types.refuse(&reason);
            None
        }
    }
}

pub fn check(context: &mut Context) {
    let Some(types) = context.types else { return };
    let mut types = types.borrow_mut();
    let path = types.file().to_string();
    let Some(root) = root_of(&mut types, &path) else { return };
    let mut found = Vec::new();
    for site in sites_in(&root) {
        let request = site.entries.iter().find(|entry| {
            is_id_field(&entry.name)
                && entry
                    .value
                    .as_ref()
                    .is_some_and(|value| is_from_request(&mut types, value))
        });
        let Some(index) = index(&mut types) else { return };
        let present: Vec<String> = site.entries.iter().map(|entry| field_key(&entry.name)).collect();
        let missing: Vec<(String, u32)> = index
            .conventions(&site.model)
            .into_iter()
            .filter(|(name, _)| !present.contains(&field_key(name)))
            .collect();
        let Some(request) = request else { continue };
        if missing.is_empty() || types.refused.is_some() {
            continue;
        }
        let Some(function) = enclosing_function(&site.call) else {
            continue;
        };
        if has_ownership_check(&function, &site.call) || is_exempt_context(&site.call) {
            continue;
        }
        found.push((site.call.clone(), message(&site, &request.name, &missing)));
    }
    if types.refused.is_some() {
        return;
    }
    drop(types);
    for (node, text) in found {
        report_node(context, RULE, &node, text);
    }
}
