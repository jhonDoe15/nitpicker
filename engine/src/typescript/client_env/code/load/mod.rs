//! What loading a module does in the browser: which modules it loads, and whether it throws without a variable.
mod calls;
mod eval;
mod exec;
pub mod memo;
mod schema;
pub mod server;
mod steady;
pub mod values;

use super::super::apps::App;
use super::module::Module;
use crate::typescript::row_fetches::find::export_name;
use oxc_ast::ast::{ExportSpecifier, Statement};
use oxc_semantic::SymbolId;
use std::collections::HashSet;
use std::path::Path;

/// A module that loading this one loads, as written.
pub struct Loaded {
    pub source: String,
    /// `import './monitor'`, which is there only for what the module does.
    pub is_bare: bool,
}

fn loaded(module: &Module, server: &HashSet<SymbolId>, statement: &Statement) -> Option<Loaded> {
    let mut is_bare = false;
    let source = match statement {
        Statement::ImportDeclaration(import) => {
            let specifiers = import.specifiers.as_ref();
            is_bare = specifiers.is_none();
            let is_kept = |symbol: SymbolId| !server.contains(&symbol) && !module.is_dropped(symbol);
            let mut symbols = specifiers
                .into_iter()
                .flatten()
                .map(|each| each.local().symbol_id.get());
            let is_loaded = is_bare || symbols.any(|symbol| symbol.is_none_or(is_kept));
            (is_loaded && !module.is_type_import(import)).then_some(&import.source)
        }
        Statement::ExportFromDeclaration(export) => {
            let is_value = |each: &ExportSpecifier| {
                !each.export_kind.is_type() && export_name(&each.local).is_some() && !server::is_server_export(each)
            };
            (!export.export_kind.is_type() && export.specifiers.iter().any(is_value)).then_some(&export.source)
        }
        Statement::ExportAllDeclaration(export) => (!export.export_kind.is_type()).then_some(&export.source),
        _ => None,
    }?;
    Some(Loaded {
        source: source.value.as_str()?.to_string(),
        is_bare,
    })
}

pub fn imports(module: &Module, server: &HashSet<SymbolId>) -> Vec<Loaded> {
    module
        .parsed
        .program
        .body
        .iter()
        .filter_map(|statement| loaded(module, server, statement))
        .collect()
}

/// The variables without which the module throws while it loads, for each statement that does.
pub fn throws(
    module: &Module,
    app: &App,
    memo: &memo::Memo,
    file: &Path,
    server: &HashSet<SymbolId>,
) -> Vec<Vec<values::Cause>> {
    eval::Eval::new(module, app, memo, file, 0).load(server)
}
