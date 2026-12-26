use super::{Answer, Module, Reach};
use crate::helpers::{Reexport, Row, Source, Visibility};

fn written(source: &Source, to: &str) -> String {
    let Some((stem, extension)) = to.rsplit_once('.') else {
        return to.to_string();
    };
    match source.suffix.as_deref() {
        Some("") => stem.to_string(),
        Some("js" | "jsx" | "mjs" | "cjs") => format!("{stem}.{}", extension.replace('t', "j")),
        Some(_) => to.to_string(),
        None if matches!(extension, "mts" | "cts" | "mjs" | "cjs") => to.to_string(),
        None => stem.to_string(),
    }
}

fn specifier(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let folders = &from[..from.len() - 1];
    let shared = folders
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(one, other)| one == other)
        .count();
    let up = folders.len() - shared;
    let lead = if up == 0 { "./".to_string() } else { "../".repeat(up) };
    format!("{lead}{}", to[shared..].join("/"))
}

fn renamed(names: Option<&[(String, String)]>, found: &str) -> Option<String> {
    match names {
        None => (found != "default").then(|| found.to_string()),
        Some(names) => names
            .iter()
            .find(|(imported, _)| imported == found)
            .map(|(_, out)| out.clone()),
    }
}

fn provides(reach: &Reach, entry: &str, name: &str, depth: usize) -> bool {
    let Some(source) = reach.sources.get(entry).filter(|_| depth < 8) else {
        return false;
    };
    source.exported.contains(name)
        || source.reexports.iter().any(|reexport| match &reexport.names {
            None => name != "default" && provides(reach, &reexport.target, name, depth + 1),
            Some(names) => names.iter().any(|(_, out)| out == name),
        })
}

fn exports(reach: &Reach, entry: &str, helper: &Row, name: &str, depth: usize) -> Option<String> {
    if entry == helper.file {
        return Some(name.to_string());
    }
    let source = reach.sources.get(entry).filter(|_| depth < 8)?;
    let through = |reexport: &Reexport| {
        let found = exports(reach, &reexport.target, helper, name, depth + 1)?;
        renamed(reexport.names.as_deref(), &found)
    };
    let (stars, listed): (Vec<&Reexport>, Vec<&Reexport>) =
        source.reexports.iter().partition(|reexport| reexport.names.is_none());
    if let Some(found) = listed.into_iter().find_map(through) {
        return Some(found);
    }
    let found = stars.iter().copied().find_map(through)?;
    let others = stars
        .iter()
        .filter(|reexport| provides(reach, &reexport.target, &found, depth + 1))
        .count();
    (!source.exported.contains(&found) && others < 2).then_some(found)
}

fn exported_name(helper: &Row) -> Option<String> {
    let named = helper.exported_as.iter().find(|name| *name != "default");
    named.or_else(|| helper.exported_as.first()).cloned()
}

fn member(helper: &Row, name: &str) -> String {
    match &helper.owner {
        Some(_) => format!("{name}.{}", helper.name),
        None => name.to_string(),
    }
}

fn clause(helper: &Row, name: &str) -> String {
    if name != "default" {
        return member(helper, name);
    }
    format!("default as {}", helper.owner.as_deref().unwrap_or(&helper.name))
}

fn typescript(reach: &Reach, from: &Source, to: &Source, helper: &Row, modules: (&Module, &Module)) -> Answer {
    let Some(name) = exported_name(helper) else {
        return Answer::No { reason: "not-exported" };
    };
    let (here, there) = modules;
    if here.dir == there.dir {
        if reach.imports.leads(&to.file, &from.file) {
            return Answer::No { reason: "cycle" };
        }
        if reach.imports.unsure(&to.file) {
            return Answer::Unknown {
                reason: "unresolved-import",
            };
        }
        let path = specifier(&from.file, &written(from, &to.file));
        return Answer::Yes {
            import: Some(format!("{} from '{path}'", clause(helper, &name))),
        };
    }
    if reach.modules.loops(there, &here.name) || reach.crosses(there, here) {
        return Answer::No { reason: "cycle" };
    }
    let declared =
        here.dependencies.contains(&there.name) || (from.test && here.dev_dependencies.contains(&there.name));
    if !declared {
        return Answer::No {
            reason: "no-dependency",
        };
    }
    match there
        .entries
        .iter()
        .find_map(|entry| exports(reach, entry, helper, &name, 0))
    {
        Some(_) if reach.imports.unsure(&to.file) => Answer::Unknown {
            reason: "unresolved-import",
        },
        Some(found) => Answer::Yes {
            import: Some(format!("{} from '{}'", clause(helper, &found), there.name)),
        },
        None if !there.entries.is_empty()
            && there
                .entries
                .iter()
                .all(|entry| reach.sources.contains_key(entry.as_str())) =>
        {
            Answer::No {
                reason: "not-exported-by-package",
            }
        }
        None => Answer::Unknown {
            reason: "package-entry-not-read",
        },
    }
}

fn java(reach: &Reach, from: &Source, to: &Source, helper: &Row, modules: (&Module, &Module)) -> Answer {
    let (here, there) = modules;
    let owner = helper.owner.clone().unwrap_or_default();
    let same_package = from.space == to.space;
    let unnamed = to.space.is_empty() && !same_package;
    if unnamed || helper.visibility == Visibility::Package && !same_package {
        return Answer::No { reason: "not-visible" };
    }
    if here.dir != there.dir {
        if reach.modules.depends(there, &here.name) {
            return Answer::No { reason: "cycle" };
        }
        if !reach.modules.depends(here, &there.name) {
            return Answer::Unknown {
                reason: "module-dependency-not-known",
            };
        }
    }
    if !same_package && reach.imports.leads(&to.space, &from.space) {
        return Answer::No { reason: "cycle" };
    }
    if !same_package && reach.imports.unsure(&to.space) {
        return Answer::Unknown {
            reason: "unresolved-import",
        };
    }
    let import = (!same_package).then(|| format!("static {owner}.{}", helper.name));
    Answer::Yes { import }
}

fn within(module: &str, outer: &str) -> bool {
    module == outer || module.strip_prefix(outer).is_some_and(|rest| rest.starts_with("::"))
}

fn open_path(reach: &Reach, from: Option<&str>, target: &str) -> Option<bool> {
    let parts: Vec<&str> = target.split("::").collect();
    let mut open = true;
    for depth in 1..parts.len() {
        let parent = parts[..depth].join("::");
        let declarer = reach.sources.values().find(|source| source.space == parent)?;
        let visibility = *declarer.modules.get(parts[depth])?;
        let public = match from {
            Some(from) => visibility != Visibility::File || within(from, &parent),
            None => visibility == Visibility::Public,
        };
        open &= public;
    }
    Some(open)
}

fn rust(reach: &Reach, from: &Source, to: &Source, helper: &Row, modules: (&Module, &Module)) -> Answer {
    let (here, there) = modules;
    if helper.traits.variant {
        return Answer::Unknown {
            reason: "conditional-build",
        };
    }
    let path = match &helper.owner {
        Some(owner) => format!("{}::{owner}::{}", to.space, helper.name),
        None => format!("{}::{}", to.space, helper.name),
    };
    let binary = from.file.ends_with("src/main.rs") || from.file.contains("src/bin/");
    let same_crate = here.dir == there.dir && !(binary && from.file != to.file);
    let below = within(&from.space, &to.space);
    match helper.visibility {
        Visibility::Restricted => {
            return Answer::Unknown {
                reason: "restricted-visibility",
            };
        }
        Visibility::File if !below => {
            return Answer::No { reason: "not-visible" };
        }
        Visibility::Package if !same_crate => {
            return Answer::No { reason: "not-visible" };
        }
        _ => {}
    }
    if !same_crate && here.dir != there.dir {
        if reach.modules.depends(there, &here.name) {
            return Answer::No { reason: "cycle" };
        }
        if !here.dependencies.contains(&there.name) {
            return Answer::No {
                reason: "no-dependency",
            };
        }
    }
    let import = Answer::Yes {
        import: (from.space != to.space).then(|| path.clone()),
    };
    if same_crate && below {
        return import;
    }
    match open_path(reach, same_crate.then_some(from.space.as_str()), &to.space) {
        Some(true) => import,
        _ => Answer::Unknown {
            reason: "module-chain-not-open",
        },
    }
}

pub fn ask(reach: &Reach, from: &Source, to: &Source, helper: &Row) -> Answer {
    if from.file == to.file {
        return Answer::Yes { import: None };
    }
    if helper.visibility == Visibility::File && reach.language != "rust" {
        return Answer::No { reason: "not-exported" };
    }
    if helper.traits.test && !from.test {
        return Answer::No { reason: "test-code" };
    }
    let (Some(here), Some(there)) = (reach.modules.owner(&from.file), reach.modules.owner(&to.file)) else {
        return Answer::Unknown { reason: "no-module" };
    };
    let modules = (here, there);
    match reach.language {
        "typescript" => typescript(reach, from, to, helper, modules),
        "java" => java(reach, from, to, helper, modules),
        _ => rust(reach, from, to, helper, modules),
    }
}
