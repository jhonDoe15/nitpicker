use crate::typescript::missing_routes::code::Modules;
use std::path::Path;
use std::rc::Rc;

pub use super::pages::of_page_handler;

const METHODS: [&str; 7] = ["GET", "HEAD", "OPTIONS", "POST", "PUT", "PATCH", "DELETE"];

#[derive(Debug)]
pub enum Accepted {
    Any,
    Only(Vec<String>),
}

impl Accepted {
    pub fn refuses(&self, method: &str) -> bool {
        match self {
            Accepted::Any => false,
            Accepted::Only(listed) => {
                let has = |name: &str| listed.iter().any(|each| each == name);
                !(has(method) || method == "OPTIONS" || method == "HEAD" && has("GET"))
            }
        }
    }
}

fn exported(modules: &Modules, path: &Path, depth: usize) -> Option<Vec<String>> {
    let module: Rc<_> = modules.load(path)?;
    if module.is_common_js || depth > 8 {
        return None;
    }
    let mut names: Vec<String> = module.exports.iter().map(|(name, _)| name.clone()).collect();
    for source in &module.stars {
        let followed = modules.followed(source, &module)?;
        names.extend(exported(modules, &followed.path, depth + 1)?);
    }
    Some(names)
}

pub fn of_route(modules: &Modules, path: &Path) -> Accepted {
    match exported(modules, path, 0) {
        Some(names) => Accepted::Only(names.into_iter().filter(|name| METHODS.contains(&name.as_str())).collect()),
        None => Accepted::Any,
    }
}
