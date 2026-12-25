//! `purity/async-exports.mts`: the names a project file exports as async functions, read once per run.
use crate::typescript::resolve::{note_unread, with_side_parsed};
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Function, Program, Statement, VariableDeclaration};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<HashSet<String>>>>>> = LazyLock::new(Default::default);

fn function_name(function: &Function, is_default: bool) -> Option<String> {
    let name = if is_default {
        Some("default".to_string())
    } else {
        function.id.as_ref().map(|id| id.name.to_string())
    };
    name.filter(|_| function.r#async)
}

fn variable_names(variables: &VariableDeclaration, found: &mut Vec<String>) {
    for declarator in &variables.declarations {
        let BindingPattern::BindingIdentifier(name) = &declarator.id else {
            continue;
        };
        let asynchronous = match &declarator.init {
            Some(Expression::ArrowFunctionExpression(arrow)) => arrow.r#async,
            Some(Expression::FunctionExpression(function)) => function.r#async,
            _ => false,
        };
        if asynchronous {
            found.push(name.name.to_string());
        }
    }
}

fn names_of(program: &Program) -> HashSet<String> {
    let mut found = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ExportDefaultDeclaration(export) => {
                if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(function) = &export.declaration {
                    found.extend(function_name(function, true));
                }
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => found.extend(function_name(function, false)),
                Declaration::VariableDeclaration(variables) => variable_names(variables, &mut found),
                _ => {}
            },
            _ => {}
        }
    }
    found.into_iter().collect()
}

/// The names, or `None` when the file does not parse cleanly.
fn read(file: &Path) -> Option<Arc<HashSet<String>>> {
    let Ok(bytes) = std::fs::read(file) else {
        return Some(Arc::default());
    };
    let text = crate::engine::encoding::typescript_lossy(&bytes);
    let path = file.to_string_lossy();
    with_side_parsed(&path, &text, |parsed| names_of(parsed.program)).map(Arc::new)
}

/// `exportIsAsyncFunction`: the file exports an async function under the name.
pub fn export_is_async_function(file: &Path, name: &str) -> bool {
    let known = CACHE.lock().expect("lock").get(file).cloned();
    let names = known.unwrap_or_else(|| {
        let names = read(file);
        CACHE.lock().expect("lock").insert(file.to_path_buf(), names.clone());
        names
    });
    if names.is_none() {
        note_unread(file);
    }
    names.is_some_and(|names| names.contains(name))
}
