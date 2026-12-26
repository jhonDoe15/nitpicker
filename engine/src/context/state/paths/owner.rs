use super::{Flow, MOST_ROUNDS, Path, Walk};
use crate::context::state::facts::{Body, Declared, Leave, Method, Open, Owner, Read, Step, each};
use std::collections::{BTreeMap, BTreeSet};

fn callees(bodies: &[Body]) -> BTreeMap<String, BTreeSet<String>> {
    let named = |body: &Body| format!("{}/{}", body.name, body.parameters);
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut calls: Vec<(String, String)> = Vec::new();
    for body in bodies {
        let entry = found.entry(named(body)).or_default();
        each(&body.steps, &mut |step| match step {
            Step::Write { field, .. } => {
                entry.insert(field.clone());
            }
            Step::Call { own: Some(own), .. } => calls.push((named(body), own.clone())),
            _ => {}
        });
    }
    for _ in 0..MOST_ROUNDS {
        for (caller, callee) in &calls {
            let inherited = found.get(callee).cloned().unwrap_or_default();
            found.entry(caller.clone()).or_default().extend(inherited);
        }
    }
    found
}

fn method(body: &Body, walk: &mut Walk) -> Method {
    let start = Path {
        flow: Flow::On,
        segment: BTreeMap::new(),
        done: BTreeSet::new(),
        checks: BTreeSet::new(),
        written: BTreeSet::new(),
    };
    let first = walk.writes.len();
    let ends = walk.all(&body.steps, vec![start]);
    for path in &ends {
        walk.leave(
            path,
            if path.flow == Flow::Throw {
                Leave::Throw
            } else {
                Leave::Return
            },
        );
    }
    let mut completing = ends
        .iter()
        .filter(|path| path.flow != Flow::Throw)
        .map(|path| &path.written);
    let stored_on_return = completing.next().cloned().unwrap_or_default();
    let stored_on_return = completing.fold(stored_on_return, |all, written| {
        all.intersection(written).cloned().collect()
    });
    for index in first..walk.writes.len() {
        let mut holding = ends
            .iter()
            .filter(|path| path.flow != Flow::Throw && path.done.contains(&index));
        let after = holding.next().map_or_default(|path| path.checks.clone());
        let after = holding.fold(after, |all, path| all.intersection(&path.checks).cloned().collect());
        let before = walk.before.remove(&index).unwrap_or_default();
        walk.writes[index].later_checks = after.difference(&before).cloned().collect();
        walk.writes[index].checks = before.into_iter().collect();
    }
    Method {
        name: body.name.clone(),
        file: body.file.clone(),
        line: body.line,
        construction: body.construction,
        deferred: body.deferred,
        parameters: body.parameters,
        always_throws: !ends.is_empty() && ends.iter().all(|path| path.flow == Flow::Throw),
        reads: std::mem::take(&mut walk.reads)
            .into_iter()
            .map(|(field, before_write)| Read { field, before_write })
            .collect(),
        calls: std::mem::take(&mut walk.calls).into_iter().collect(),
        groups: std::mem::take(&mut walk.groups).into_iter().collect(),
        stored_on_return,
        plain: body.plain.clone(),
        tested: body.tested.clone(),
    }
}

pub fn owner(declared: Declared) -> Owner {
    let Declared {
        name,
        kind,
        line,
        extends,
        mut fields,
        bodies,
    } = declared;
    let names = fields.iter().map(|field| field.name.clone()).collect();
    let mut walk = Walk {
        fields: names,
        callees: callees(&bodies),
        ..Walk::default()
    };
    let mut methods = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        walk.method = index;
        walk.seen.clear();
        walk.overflow = false;
        walk.before.clear();
        let first = walk.writes.len();
        methods.push(method(body, &mut walk));
        if walk.overflow {
            let unsure: BTreeSet<&String> = walk.writes[first..].iter().map(|write| &write.field).collect();
            for field in fields.iter_mut().filter(|field| unsure.contains(&field.name)) {
                field.open.get_or_insert(Open::TooManyPaths);
            }
        }
    }
    Owner {
        name,
        kind,
        line,
        extends,
        fields,
        methods,
        writes: walk.writes,
    }
}
