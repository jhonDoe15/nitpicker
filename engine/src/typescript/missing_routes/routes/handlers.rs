use crate::typescript::missing_routes::code::{At, Expr, Module, Modules};
use oxc_ast::ast::{ExportDefaultDeclarationKind, Expression, FormalParameters, Program, Statement};
use std::path::Path;
use std::rc::Rc;

use super::pages::of_page_handler;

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
        Some(names) => Accepted::Only(
            names
                .into_iter()
                .filter(|name| METHODS.contains(&name.as_str()))
                .collect(),
        ),
        None => Accepted::Any,
    }
}

fn reads_the_method(modules: &Modules, module: &Rc<Module>, depth: usize) -> bool {
    let text = crate::engine::source::read_text(&module.path);
    text.is_none_or(|text| text.contains("method"))
        || depth < 2
            && module
                .imports
                .iter()
                .filter_map(|source| modules.followed(source, module))
                .any(|imported| reads_the_method(modules, &imported, depth + 1))
}

fn only_passes_on(modules: &Modules, at: &At, depth: usize) -> bool {
    let found = modules.resolve(at, None);
    let Expr::Call(callee, args) = &found.value else {
        return true;
    };
    let wrapper = modules.resolve(&found.with(callee), None);
    let is_read = matches!(wrapper.value, Expr::Function(_)) && !reads_the_method(modules, &wrapper.module, 0);
    let inner = args
        .first()
        .is_none_or(|inner| depth < 4 && only_passes_on(modules, &found.with(inner), depth + 1));
    is_read && inner
}

pub fn of_page(modules: &Modules, path: &Path) -> Accepted {
    let Some(module) = modules.load(path) else {
        return Accepted::Any;
    };
    let exported = module.exports.iter().find(|(name, _)| name == "default");
    match exported {
        Some((_, value)) if !only_passes_on(modules, &At::new(&module, value), 0) => Accepted::Any,
        _ => of_page_handler(path),
    }
}

pub(super) fn handler<'s, 'a>(program: &'s Program<'a>) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    let exported = program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => Some(&export.declaration),
        _ => None,
    })?;
    match exported {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
            Some((&function.params, function.body.as_ref()?.statements.as_slice()))
        }
        other => match wrapped(other.as_expression()?) {
            Expression::Identifier(name) => named(program, name.name.as_str()),
            value => of_value(value),
        },
    }
}

fn wrapped<'s, 'a>(value: &'s Expression<'a>) -> &'s Expression<'a> {
    let value = value.get_inner_expression();
    let Expression::CallExpression(call) = value else {
        return value;
    };
    match call.arguments.as_slice() {
        [only] => only.as_expression().map_or(value, wrapped),
        _ => value,
    }
}

fn of_value<'s, 'a>(value: &'s Expression<'a>) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    match value {
        Expression::FunctionExpression(function) => {
            Some((&function.params, function.body.as_ref()?.statements.as_slice()))
        }
        Expression::ArrowFunctionExpression(arrow) => {
            Some((&arrow.params, arrow.body.as_function_body()?.statements.as_slice()))
        }
        _ => None,
    }
}

fn named<'s, 'a>(program: &'s Program<'a>, wanted: &str) -> Option<(&'s FormalParameters<'a>, &'s [Statement<'a>])> {
    program.body.iter().find_map(|statement| match statement {
        Statement::FunctionDeclaration(function) if function.id.as_ref().is_some_and(|id| id.name == wanted) => {
            Some((&*function.params, function.body.as_ref()?.statements.as_slice()))
        }
        Statement::VariableDeclaration(variables) => variables.declarations.iter().find_map(|declarator| {
            let is_it = declarator
                .id
                .get_binding_identifiers()
                .iter()
                .any(|id| id.name == wanted);
            is_it
                .then(|| of_value(declarator.init.as_ref()?.get_inner_expression()))
                .flatten()
        }),
        _ => None,
    })
}
