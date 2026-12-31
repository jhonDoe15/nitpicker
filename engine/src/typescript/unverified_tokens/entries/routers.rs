//! Which names are routers, and where each is mounted.
use super::servers::{Registered, Router};
use crate::typescript::value_flow::{Export, Module, Project, Top, segments};
use oxc_ast::ast::Expression;

pub struct Mount<'a> {
    pub parent: Router,
    pub at: u32,
    pub path: Option<String>,
    pub router: Router,
    pub steps: Vec<&'a Expression<'a>>,
}

/// Whether a name of a module stands for a router, which answers nothing until it is mounted.
pub fn is_router(module: &Module, name: &str) -> bool {
    let Some(Top::Variable(declarator)) = module.tops.get(name) else {
        return false;
    };
    let Some(init) = &declarator.init else {
        return false;
    };
    let mut chain = Vec::new();
    segments(init, &mut chain);
    chain.last().is_some_and(|last| last == "Router")
}

/// The router that an argument of `use` names, here or in the module it is imported from.
fn mounted(project: &mut Project<'_>, module: usize, expression: &Expression) -> Option<Router> {
    let Expression::Identifier(name) = expression else {
        return None;
    };
    let source = project.modules[module].clone();
    if is_router(&source, &name.name) {
        return Some(Router {
            module,
            name: name.name.to_string(),
        });
    }
    let import = source.imports.get(name.name.as_str())?;
    let target = project.follow(module, &import.source)?;
    let found = project.modules[target].clone();
    let wanted = import.name.as_deref().unwrap_or("default");
    let local = match found.exports.get(wanted) {
        Some(Export::Local(local)) => local.clone(),
        _ => return None,
    };
    is_router(&found, &local).then_some(Router {
        module: target,
        name: local,
    })
}

/// Splits what one `use` runs into what it runs and the routers it mounts there.
fn split<'a>(project: &mut Project<'a>, one: &mut Registered<'a>) -> Vec<Mount<'a>> {
    let mut mounts = Vec::new();
    let mut kept = Vec::new();
    for expression in std::mem::take(&mut one.steps) {
        let Some(router) = mounted(project, one.on.module, expression) else {
            kept.push(expression);
            continue;
        };
        mounts.push(Mount {
            parent: one.on.clone(),
            at: one.at,
            path: one.path.clone(),
            router,
            steps: kept.clone(),
        });
    }
    if mounts.is_empty() {
        one.steps = kept;
    }
    mounts
}

/// Takes the routers out of what each `use` runs, and says where each is mounted.
pub fn mounts<'a>(project: &mut Project<'a>, uses: &mut [Registered<'a>]) -> Vec<Mount<'a>> {
    uses.iter_mut().flat_map(|one| split(project, one)).collect()
}
