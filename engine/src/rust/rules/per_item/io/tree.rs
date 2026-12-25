use super::looped;
use crate::rust::rules::per_item::batch::around::place::other_work;
use crate::rust::rules::per_item::batch::around::worth_it;
use crate::rust::rules::per_item::batch::helper::{parameters, reads_parameter, varying_arguments};
use crate::rust::rules::per_item::batch::{Statement, statement};
use crate::rust::rules::per_item::graph::{Site, called, declared};
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::support::{View, callee, calls, outer_function};

pub fn grown(view: &View, call: u32) -> Option<(Site, String)> {
    let function = outer_function(view, call)?;
    let own = declared(view, function)?;
    if callee(view, call) != view.field(function, "name").map(|name| view.text(name)) || called(view, call)? != own {
        return None;
    }
    let around = looped(view, call, false).filter(|around| worth_it(view, *around, call))?;
    let mut queries = calls(view, function)
        .into_iter()
        .filter_map(|inner| Some((inner, library(view, inner)?)));
    let (query, library) = queries.next().filter(|_| queries.next().is_none())?;
    let reads = statement(view, query, library) == Some(Statement::Lookup);
    let alone = other_work(view, function, query)
        .into_iter()
        .all(|other| other.as_ref() == Some(&own));
    let varying = varying_arguments(view, around, call);
    let keyed = parameters(view, function)
        .into_iter()
        .enumerate()
        .any(|(at, parameter)| varying.contains(&at) && reads_parameter(view, query, library, parameter));
    let (site, inner) = (Site::of(view, call), Site::of(view, query).text);
    let message = format!(
        "`{}` calls itself for every item it finds and runs `{inner}` each time, one round trip per item of the whole \
         tree: read the tree with one recursive query (`with recursive`), or one level at a time with a list of keys.",
        site.text
    );
    (reads && alone && keyed).then_some((site, message))
}
