//! What only the server functions of a page use, which Next.js drops from the browser build.
use super::super::module::Module;
use crate::typescript::row_fetches::find::export_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, ExportSpecifier, Statement};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

const SERVER_FUNCTIONS: [&str; 3] = ["getServerSideProps", "getStaticProps", "getStaticPaths"];

pub fn is_server_export(specifier: &ExportSpecifier) -> bool {
    export_name(&specifier.exported).is_some_and(|name| SERVER_FUNCTIONS.contains(&name))
}

/// The places that export a server function: `export const getStaticProps = ...` and `export { getStaticProps }`.
fn exports(module: &Module) -> Vec<Span> {
    let mut spans = Vec::new();
    for statement in &module.parsed.program.body {
        match statement {
            Statement::ExportDeclaration(export) => {
                let names = match &export.declaration {
                    Declaration::FunctionDeclaration(function) => {
                        function.id.iter().map(|id| id.name.as_str()).collect()
                    }
                    Declaration::VariableDeclaration(variables) => {
                        let ids = variables
                            .declarations
                            .iter()
                            .flat_map(|each| each.id.get_binding_identifiers());
                        ids.map(|id| id.name.as_str()).collect()
                    }
                    _ => Vec::new(),
                };
                if names.iter().any(|name| SERVER_FUNCTIONS.contains(name)) {
                    spans.push(export.span);
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                let server = export.specifiers.iter().filter(|specifier| is_server_export(specifier));
                spans.extend(server.map(|specifier| specifier.span));
            }
            _ => {}
        }
    }
    spans
}

/// The top-level names that only the server functions use.
pub fn server_symbols(module: &Module) -> HashSet<SymbolId> {
    let mut spans = exports(module);
    let mut server = HashSet::new();
    if spans.is_empty() {
        return server;
    }
    let scoping = module.semantic.scoping();
    let top: Vec<SymbolId> = scoping.iter_bindings_in(scoping.root_scope_id()).collect();
    loop {
        let mut grew = false;
        for symbol in &top {
            let within = |span: Span| {
                spans
                    .iter()
                    .any(|outer| outer.start <= span.start && span.end <= outer.end)
            };
            let mut uses = module.value_uses(*symbol).map(|id| module.span(id)).peekable();
            if server.contains(symbol) || uses.peek().is_none() || !uses.all(within) {
                continue;
            }
            server.insert(*symbol);
            if matches!(
                module.declaration(*symbol),
                AstKind::VariableDeclarator(_) | AstKind::Function(_)
            ) {
                spans.push(module.declaration(*symbol).span());
            }
            grew = true;
        }
        if !grew {
            return server;
        }
    }
}
