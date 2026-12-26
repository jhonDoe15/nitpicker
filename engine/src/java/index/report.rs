use super::fixed_paths::fixed_paths;
use super::query::{Answer, View};
use super::settle::bounded_thread_locals;
use super::store::Index;
use super::summary::Symbol;
use super::test_bases::shared_test_bases;
use super::unread_parameters::unread_parameters;
use super::unread_settings::unread_settings;
use super::unused_methods::unused_methods;
use crate::engine::report;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

pub fn counters(view: &View) -> Value {
    let modules: Vec<Value> = view
        .index
        .modules
        .iter()
        .map(|(id, module)| {
            let [types, members, references, named] = module.bytes();
            json!({
                "id": id,
                "unknown": view.blind(id),
                "problems": module.problems,
                "types": module.types.len(),
                "members": module.types.iter().map(|found| found.members.len()).sum::<usize>(),
                "references": module.references.len(),
                "bytes": { "types": types, "members": members, "references": references, "named": named },
            })
        })
        .collect();
    let mut findings = unread_settings(view);
    findings.extend(unused_methods(view));
    findings.extend(unread_parameters(view));
    let body = json!({
        "findings": findings,
        "sources": compiled_sources(view),
        "modules": modules,
        "nameBytes": view.index.names.bytes(),
        "boundedThreadLocals": bounded_thread_locals(view),
        "fixedPaths": fixed_paths(view),
        "sharedTestBases": shared_test_bases(view),
        "openBodies": text(view.index, &view.open_bodies()),
    });
    report::facts("build-index", Vec::new(), body)
}

fn compiled_sources<'a>(view: &View<'a>) -> BTreeSet<&'a Path> {
    let types = view.index.modules.values().flat_map(|module| &module.types);
    types
        .filter_map(|found| found.source.as_deref())
        .filter(|source| source.extension().is_some_and(|kind| kind == "java"))
        .collect()
}

fn text<'a>(index: &'a Index, symbols: &[Symbol]) -> Vec<&'a str> {
    let mut found: Vec<&str> = symbols.iter().map(|symbol| index.names.text(*symbol)).collect();
    found.sort_unstable();
    found
}

fn shown<T>(answer: Answer<T>, known: impl FnOnce(T) -> Value) -> Value {
    match answer {
        Answer::Known(value) => known(value),
        Answer::Unknown(why) => json!({ "unknown": why }),
    }
}

fn symbol(view: &View, name: Symbol) -> Value {
    let index = view.index;
    let users = shown(view.users(name), |users| {
        users
            .iter()
            .map(|user| {
                json!(format!(
                    "{:?} {:?} {}",
                    user.kind,
                    user.role,
                    index.names.text(user.from)
                ))
            })
            .collect()
    });
    let mut line = json!({
        "symbol": index.names.text(name),
        "users": users,
        "published": shown(view.published(name), |published| json!(published)),
    });
    if view.named(name) {
        line["named"] = json!(true);
    }
    let overridden = view.overridden(name);
    if !overridden.is_empty() {
        line["overrides"] = json!(text(index, &overridden));
    }
    line
}

pub fn answers(view: &View) -> String {
    let index = view.index;
    let mut lines = Vec::new();
    for (module, found) in index
        .modules
        .iter()
        .flat_map(|(id, module)| module.types.iter().map(move |found| (id, found)))
    {
        let mut line = symbol(view, found.name);
        line["module"] = json!(module);
        line["role"] = json!(format!("{:?}", found.role));
        line["subtypes"] = shown(view.subtypes(found.name), |below| json!(text(index, &below)));
        line["extendsOutside"] = json!(view.extends_outside(found.name));
        lines.push(line);
        for member in &found.members {
            let mut line = symbol(view, member.name);
            line["module"] = json!(module);
            if let Answer::Known(found) = view.overriders(member.name)
                && !found.is_empty()
            {
                line["overriders"] = json!(text(index, &found));
            }
            lines.push(line);
        }
    }
    lines.sort_by_cached_key(|line| (line["symbol"].to_string(), line["module"].to_string()));
    lines.iter().map(|line| format!("{line}\n")).collect()
}
