use super::axios::Changed;
use crate::typescript::missing_routes::code::{At, Call, Env, Expr, Module, Modules};
use std::path::PathBuf;
use std::rc::Rc;

const VERBS: [&str; 8] = ["get", "delete", "head", "options", "post", "put", "patch", "request"];
const GLOBALS: [&str; 3] = ["window", "globalThis", "self"];

pub enum Client {
    Fetch,
    Beacon,
    Events,
    Axios {
        verb: Option<String>,
        instance: Option<Instance>,
    },
    Swr,
    Function(Rc<Module>, usize),
    Other,
}

#[derive(Clone)]
pub struct Instance {
    pub key: (PathBuf, usize),
    pub settings: At,
}

pub fn axios_instance(modules: &Modules, at: &At, env: Option<&Env>) -> Option<Option<Instance>> {
    let found = modules.resolve(at, env);
    match &found.value {
        Expr::Import(source, name) if source == "axios" && matches!(name.as_str(), "default" | "*") => Some(None),
        Expr::Call(callee, args) => {
            let Expr::Member(of, create) = &**callee else {
                return None;
            };
            if create != "create" || axios_instance(modules, &found.with(of), env).is_none() {
                return None;
            }
            let kept = found.through.as_ref().filter(|(path, _)| *path == found.module.path);
            let key = kept.cloned().unwrap_or_else(|| (found.module.path.clone(), usize::MAX));
            Some(Some(Instance {
                key,
                settings: found.with(args.first().unwrap_or(&Expr::Nothing)),
            }))
        }
        _ => None,
    }
}

fn is_global(value: &Expr, name: &str) -> bool {
    matches!(value, Expr::Global(global) if global == name)
}

fn method(modules: &Modules, at: &At, object: &Expr, name: &str, env: Option<&Env>) -> Client {
    if name == "sendBeacon" && is_global(&modules.resolve(&at.with(object), env).value, "navigator") {
        return Client::Beacon;
    }
    match axios_instance(modules, &at.with(object), env) {
        Some(instance) if VERBS.contains(&name) => Client::Axios {
            verb: Some(name.to_string()),
            instance,
        },
        _ => Client::Other,
    }
}

pub fn client_of(modules: &Modules, module: &Rc<Module>, call: &Call, env: Option<&Env>) -> Client {
    let at = At::new(module, &call.callee);
    if let Expr::Member(object, name) = &call.callee {
        let found = method(modules, &at, object, name, env);
        if !matches!(found, Client::Other) {
            return found;
        }
    }
    let found = modules.resolve(&at, env);
    match &found.value {
        Expr::Global(name) if name == "fetch" && !call.is_new => Client::Fetch,
        Expr::Global(name) if name == "EventSource" && call.is_new => Client::Events,
        Expr::Member(object, name) if GLOBALS.iter().any(|global| is_global(object, global)) && name == "fetch" => {
            Client::Fetch
        }
        Expr::Import(source, name) if name == "default" && matches!(source.as_str(), "swr" | "swr/immutable") => {
            Client::Swr
        }
        Expr::Function(function) if !call.is_new => Client::Function(found.module.clone(), *function),
        _ => match axios_instance(modules, &at, env) {
            Some(instance) if !call.is_new => Client::Axios { verb: None, instance },
            _ => Client::Other,
        },
    }
}

pub fn replaces_fetch(files: &[Rc<Module>]) -> bool {
    files
        .iter()
        .flat_map(|module| &module.writes)
        .any(|(object, property, _)| {
            property == "fetch"
                && ["window", "globalThis", "global", "self"]
                    .iter()
                    .any(|name| is_global(object, name))
        })
}

pub fn changes_axios(modules: &Modules, files: &[Rc<Module>]) -> Changed {
    let mut changed = Changed::default();
    for module in files {
        for (object, property, _) in &module.writes {
            let Expr::Member(of, defaults) = object else { continue };
            if defaults == "defaults" && matches!(property.as_str(), "baseURL" | "adapter") {
                changed.add(axios_instance(modules, &At::new(module, of), None));
            }
        }
        for call in &module.calls {
            changed.intercepted(modules, module, call);
        }
    }
    changed
}
