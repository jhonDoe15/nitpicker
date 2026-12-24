//! What loading a module does in the browser: which modules it loads, and whether it throws without a variable.
mod access;
mod eval;
mod exec;
mod schema;
pub mod values;

use super::super::apps::App;
use super::module::Module;
use crate::typescript::row_fetches::find::export_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, Statement};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;
use std::path::Path;

const SERVER_FUNCTIONS: [&str; 3] = ["getServerSideProps", "getStaticProps", "getStaticPaths"];

/// The top-level names that only the server functions of a page use, which Next.js drops from the browser build.
pub fn server_symbols(module: &Module) -> HashSet<SymbolId> {
    let mut spans: Vec<Span> = Vec::new();
    for statement in &module.parsed.program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        let names = match &export.declaration {
            Declaration::FunctionDeclaration(function) => function.id.iter().map(|id| id.name.as_str()).collect(),
            Declaration::VariableDeclaration(variables) => {
                let ids = variables.declarations.iter().flat_map(|each| each.id.get_binding_identifiers());
                ids.map(|id| id.name.as_str()).collect()
            }
            _ => Vec::new(),
        };
        if names.iter().any(|name| SERVER_FUNCTIONS.contains(name)) {
            spans.push(export.span);
        }
    }
    let mut server = HashSet::new();
    if spans.is_empty() {
        return server;
    }
    let scoping = module.semantic.scoping();
    let top: Vec<SymbolId> = scoping.iter_bindings_in(scoping.root_scope_id()).collect();
    loop {
        let mut grew = false;
        for symbol in &top {
            let within = |span: Span| spans.iter().any(|outer| outer.start <= span.start && span.end <= outer.end);
            let mut uses = module.uses(*symbol).map(|id| module.span(id)).peekable();
            if server.contains(symbol) || uses.peek().is_none() || !uses.all(within) {
                continue;
            }
            server.insert(*symbol);
            if matches!(module.declaration(*symbol), AstKind::VariableDeclarator(_) | AstKind::Function(_)) {
                spans.push(module.declaration(*symbol).span());
            }
            grew = true;
        }
        if !grew {
            return server;
        }
    }
}

/// The modules that loading this one loads, as written.
pub fn imports<'b>(module: &Module<'b>, server: &HashSet<SymbolId>) -> Vec<&'b str> {
    let mut sources = Vec::new();
    for statement in &module.parsed.program.body {
        let source = match statement {
            Statement::ImportDeclaration(import) => {
                let mut specifiers = import.specifiers.iter().flatten().peekable();
                let only_server = specifiers.peek().is_some()
                    && specifiers.all(|each| each.local().symbol_id.get().is_some_and(|id| server.contains(&id)));
                (!module.is_type_import(import) && !only_server).then_some(&import.source)
            }
            Statement::ExportFromDeclaration(export) => {
                let is_type = export.export_kind.is_type()
                    || !export.specifiers.is_empty() && export.specifiers.iter().all(|each| each.export_kind.is_type());
                (!is_type && export.specifiers.iter().any(|each| export_name(&each.local).is_some()))
                    .then_some(&export.source)
            }
            Statement::ExportAllDeclaration(export) => (!export.export_kind.is_type()).then_some(&export.source),
            _ => None,
        };
        sources.extend(source.and_then(|source| source.value.as_str()));
    }
    sources
}

/// The variables without which the module throws while it loads.
pub fn throws(module: &Module, app: &App, file: &Path, server: &HashSet<SymbolId>) -> Vec<values::Cause> {
    eval::Eval::new(module, app, file, 0).load(server)
}
