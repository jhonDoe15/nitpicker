//! Which switches of the head send a member that the change adds to their default without saying so.
use super::model::{ClosedSet, Read, Switch, is_java, mentions};
use super::over::Project;
use std::collections::HashMap;
use std::path::Path;

pub struct Finding {
    pub switch: Switch,
    pub set: String,
    pub added: Vec<String>,
}

struct Grown<'r> {
    before: &'r ClosedSet,
    now: &'r ClosedSet,
    added: Vec<String>,
}

fn grown<'r>(base: &'r [ClosedSet], head: &'r [ClosedSet]) -> Vec<Grown<'r>> {
    type Key<'r> = (&'r str, &'r str, &'r Option<String>);
    let mut old: HashMap<Key, Vec<&ClosedSet>> = HashMap::new();
    for set in base {
        old.entry((&set.file, &set.name, &set.tag)).or_default().push(set);
    }
    let mut found = Vec::new();
    for now in head {
        let key = (now.file.as_str(), now.name.as_str(), &now.tag);
        let Some([before]) = old.get(&key).map(Vec::as_slice) else {
            continue;
        };
        let added: Vec<String> = now
            .members
            .iter()
            .filter(|member| !before.members.contains(member))
            .cloned()
            .collect();
        if !added.is_empty() && before.members.len() > 1 {
            found.push(Grown { before, now, added });
        }
    }
    found
}

pub fn findings(base: &Read, head: &Read, root: &Path) -> Vec<Finding> {
    let mut found = Vec::new();
    let project = Project::of(root, head);
    for Grown { before, now, added } in grown(&base.sets, &head.sets) {
        for switch in &head.switches {
            let candidate = is_java(&switch.file) == is_java(&now.file)
                && switch.names_all(&before.members)
                && switch.named.iter().all(|name| now.members.contains(name))
                && !switch.is_shared
                && !switch.is_loud()
                && !switch.passes_on()
                && (now.tag.is_none() || !switch.passes_on_holder());
            if !candidate {
                continue;
            }
            let left: Vec<String> = added
                .iter()
                .filter(|member| !switch.named.contains(member) && !mentions(&switch.around, member))
                .cloned()
                .collect();
            let stood = base.switches.iter().any(|old| {
                old.file == switch.file
                    && old.over == switch.over
                    && old.names_all(&before.members)
                    && old.fallback == switch.fallback
            });
            if !left.is_empty() && stood && project.is_over(switch, now) {
                found.push(Finding {
                    switch: switch.clone(),
                    set: now.name.clone(),
                    added: left,
                });
            }
        }
    }
    let place = |one: &Finding| (one.switch.file.clone(), one.switch.line, one.switch.column);
    found.sort_by_key(place);
    found.dedup_by_key(|one| place(one));
    found
}
