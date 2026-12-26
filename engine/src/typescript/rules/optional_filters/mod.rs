//! `no-optional-orm-filter`: a query whose filter takes a value that can be `undefined`. Prisma, and TypeORM
//! before 1.0, leave such a condition out, and the query then matches rows it was never meant to.
mod clients;
mod sites;
mod values;

use crate::typescript::rules::Context;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::text_of;
use crate::typescript::rules::program_index::{report_node, root_of};
use crate::typescript::rules::record_scope::sites::is_owner_field;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::strings::is_space;
use crate::typescript::types::tables::kind as k;
use sites::{Client, Reach, Site};
use values::Value;
use values::checks::{Checks, checks_in};
use values::guards::is_guarded;
use values::origins::{Kind, may_be_undefined, origin_of};

const RULE: &str = "no-optional-orm-filter";
const MAX_VALUE: usize = 60;

fn effect(reach: Reach) -> &'static str {
    match reach {
        Reach::Write => "changes or deletes rows it should leave alone",
        Reach::Record => "returns a record that belongs to something else",
        Reach::List => "answers from every row, not only the matching ones",
    }
}

fn shown(value: &At) -> String {
    let words: Vec<&str> = text_of(value).split(is_space).filter(|word| !word.is_empty()).collect();
    let text = words.join(" ");
    match text.char_indices().nth(MAX_VALUE) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text,
    }
}

fn message(site: &Site, client: Client, value: &Value) -> String {
    format!(
        "`{}` can be `undefined` here. {} then leaves the `{}` condition out, and `{}` {}. Check the value first and stop when it is \
         missing, so the query always has its condition.",
        shown(&value.node),
        client.name(),
        value.key,
        site.method,
        effect(site.reach)
    )
}

/// A field that says which one record, or which person.
fn is_keyed(key: &str) -> bool {
    key == "email" || key == "id" || key.ends_with("_id") || key.ends_with("Id")
}

fn matters(types: &mut Types, value: &Value, reach: Reach, alone: bool) -> bool {
    let origin = origin_of(types, &value.node);
    match origin.kind {
        Kind::Chosen => false,
        Kind::Local => reach != Reach::List || is_owner_field(&value.key) || (origin.identity && is_keyed(&value.key)),
        Kind::Input => reach != Reach::List && alone && !origin.identity,
    }
}

fn findings_at(types: &mut Types, site: &Site, checks: &mut Checks) -> Vec<(At, String)> {
    let filter = values::values_of_filter(types, &site.filter);
    let alone = filter.whole && filter.values.len() == 1;
    let optional: Vec<Value> = filter
        .values
        .into_iter()
        .filter(|value| !value.node.is(k::ELEMENT_ACCESS_EXPRESSION) && may_be_undefined(types, &value.node))
        .collect();
    if optional.is_empty() {
        return Vec::new();
    }
    let Some(client) = clients::dropping_client(types, site) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for value in optional {
        if matters(types, &value, site.reach, alone) && !is_guarded(types, &value, &site.call, checks) {
            found.push((value.node.clone(), message(site, client, &value)));
        }
    }
    found
}

pub fn check(context: &mut Context) {
    let Some(types) = context.types else { return };
    if !sites::may_filter(context.file.text) {
        return;
    }
    let mut types = types.borrow_mut();
    let path = types.file().to_string();
    let Some(root) = root_of(&mut types, &path) else { return };
    let mut found: Vec<(At, String)> = Vec::new();
    let sites = sites::sites_in(&root);
    let mut checks = if sites.is_empty() {
        Checks::default()
    } else {
        checks_in(&root)
    };
    for site in sites {
        for finding in findings_at(&mut types, &site, &mut checks) {
            match found.iter_mut().find(|(node, _)| node.same(&finding.0)) {
                Some(earlier) => *earlier = finding,
                None => found.push(finding),
            }
        }
    }
    if types.refused.is_some() {
        return;
    }
    drop(types);
    for (node, text) in found {
        report_node(context, RULE, &node, text);
    }
}
