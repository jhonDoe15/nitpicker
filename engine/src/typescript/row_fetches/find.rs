//! The function a name stands for in a module, followed through imports, re-exports and wrappers such as `memo`.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use oxc_ast::ast::{
    Argument, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters, Function, FunctionBody,
    ImportDeclarationSpecifier, ModuleExportName, Program, Statement,
};
use std::path::Path;

const MAX_DEPTH: usize = 8;
const WRAPPERS: [&str; 3] = ["memo", "forwardRef", "observer"];
/// A file that fills the query cache or batches lookups may answer its rows from one request.
const CACHE_CALLS: [&str; 5] = [
    "setQueryData",
    "setQueriesData",
    "prefetchQuery",
    "prefetchInfiniteQuery",
    "ensureQueryData",
];
const BATCHING: [&str; 4] = [
    "<SWRConfig",
    "from 'dataloader'",
    "from \"dataloader\"",
    "@yornaath/batshit",
];

fn called(text: &str, name: &str) -> bool {
    text.match_indices(name)
        .any(|(at, _)| text[at + name.len()..].starts_with(['(', '<']))
}

#[derive(Clone, Copy)]
pub struct Module<'b, 'a> {
    pub path: &'b str,
    pub text: &'b str,
    pub program: &'b Program<'a>,
}

impl<'b> Module<'b, '_> {
    pub fn of(parsed: &ParsedFile<'b>) -> Module<'b, 'b> {
        Module {
            path: parsed.path,
            text: parsed.text,
            program: parsed.program,
        }
    }

    pub fn batches(&self) -> bool {
        CACHE_CALLS.iter().any(|name| called(self.text, name)) || BATCHING.iter().any(|sign| self.text.contains(sign))
    }

    /// The number a top-level `const` of the module is written as.
    pub fn constant(&self, name: &str) -> Option<f64> {
        let declarations = self.program.body.iter().filter_map(|statement| match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        });
        let mut variables = declarations.filter_map(|declaration| match declaration {
            Declaration::VariableDeclaration(variables) => Some(&variables.declarations),
            _ => None,
        });
        let found = variables.find_map(|list| {
            list.iter()
                .find(|each| each.id.get_binding_identifier().is_some_and(|id| id.name == name))
        })?;
        match found.init.as_ref()? {
            Expression::NumericLiteral(literal) => Some(literal.value),
            _ => None,
        }
    }

    /// The package or path a local name was imported from, and the name it has there.
    pub fn import(&self, name: &str) -> Option<(&'b str, &'b str)> {
        self.program.body.iter().find_map(|statement| {
            let Statement::ImportDeclaration(import) = statement else {
                return None;
            };
            let source = import.source.value.as_str()?;
            import
                .specifiers
                .iter()
                .flatten()
                .find_map(|specifier| match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(each) if each.local.name == name => {
                        Some((source, export_name(&each.imported)?))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(each) if each.local.name == name => {
                        Some((source, "default"))
                    }
                    _ => None,
                })
        })
    }
}

pub fn export_name<'b>(name: &'b ModuleExportName) -> Option<&'b str> {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.as_str(),
        ModuleExportName::IdentifierName(identifier) => Some(identifier.name.as_str()),
        ModuleExportName::IdentifierReference(identifier) => Some(identifier.name.as_str()),
    }
}

#[derive(Clone, Copy)]
pub enum Body<'b, 'a> {
    Block(&'b FunctionBody<'a>),
    Expression(&'b Expression<'a>),
}

#[derive(Clone, Copy)]
pub struct Callable<'b, 'a> {
    pub params: &'b FormalParameters<'a>,
    pub body: Body<'b, 'a>,
}

pub fn function<'b, 'a>(function: &'b Function<'a>) -> Option<Callable<'b, 'a>> {
    let body = function.body.as_deref().filter(|_| !function.generator)?;
    Some(Callable {
        params: &function.params,
        body: Body::Block(body),
    })
}

/// What a module declares under a name: a function, or a name to look for in its place.
enum Declared<'b, 'a> {
    Function(Callable<'b, 'a>),
    Alias(&'b str),
}

fn value<'b, 'a>(expression: &'b Expression<'a>) -> Option<Declared<'b, 'a>> {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => Some(Declared::Alias(identifier.name.as_str())),
        Expression::FunctionExpression(found) => function(found).map(Declared::Function),
        Expression::ArrowFunctionExpression(arrow) => {
            let body = match arrow.get_expression() {
                Some(expression) => Body::Expression(expression),
                None => Body::Block(arrow.get_function_body()?),
            };
            Some(Declared::Function(Callable {
                params: &arrow.params,
                body,
            }))
        }
        Expression::CallExpression(call) => {
            let callee = match call.callee.get_inner_expression() {
                Expression::Identifier(identifier) => identifier.name.as_str(),
                Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                _ => return None,
            };
            let wrapped = call.arguments.first().filter(|_| WRAPPERS.contains(&callee));
            value(wrapped.and_then(Argument::as_expression)?)
        }
        _ => None,
    }
}

fn declaration<'b, 'a>(declaration: &'b Declaration<'a>, name: &str) -> Option<Option<Declared<'b, 'a>>> {
    match declaration {
        Declaration::FunctionDeclaration(found) => {
            let named = found.id.as_ref().is_some_and(|id| id.name == name);
            named.then(|| function(found).map(Declared::Function))
        }
        Declaration::VariableDeclaration(variables) => variables.declarations.iter().find_map(|each| {
            let named = each.id.get_binding_identifier().is_some_and(|id| id.name == name);
            let init = each.init.as_ref().filter(|_| named && variables.kind.is_const())?;
            Some(value(init))
        }),
        _ => None,
    }
}

fn default_value<'b, 'a>(module: Module<'b, 'a>) -> Option<Declared<'b, 'a>> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(found) => function(found).map(Declared::Function),
            other => value(other.as_expression()?),
        },
        _ => None,
    })
}

fn declared<'b, 'a>(module: Module<'b, 'a>, name: &str, exported: bool) -> Option<Option<Declared<'b, 'a>>> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDeclaration(export) => declaration(&export.declaration, name),
        Statement::ExportDefaultDeclaration(export) if !exported => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(found) => {
                let named = found.id.as_ref().is_some_and(|id| id.name == name);
                named.then(|| function(found).map(Declared::Function))
            }
            _ => None,
        },
        other => other
            .as_declaration()
            .filter(|_| !exported)
            .and_then(|found| declaration(found, name)),
    })
}

/// What to do with a function once it is found, in the module that declares it.
pub type Visit<'v> = dyn FnMut(Module, Callable) + 'v;

/// The export names already looked for, so that barrels that export each other end.
type Seen = Vec<(String, String)>;

struct Search<'v, 'w> {
    visit: &'w mut Visit<'v>,
    seen: Seen,
    batched: bool,
    /// Look into modules that fill the query cache or batch lookups too.
    reads_batching: bool,
}

impl Search<'_, '_> {
    fn found(&mut self, module: Module, found: &Declared, depth: usize) {
        match found {
            Declared::Function(callable) => (self.visit)(module, *callable),
            Declared::Alias(name) => self.local(module, name, depth + 1),
        }
    }

    fn local(&mut self, module: Module, name: &str, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Some(found) = declared(module, name, false) {
            if let Some(found) = found {
                self.found(module, &found, depth);
            }
        } else if let Some((source, exported)) = module.import(name) {
            self.file(module, source, exported, depth + 1);
        }
    }

    fn file(&mut self, module: Module, source: &str, name: &str, depth: usize) {
        let Some(file) = Modules::shared().followed(source, Path::new(module.path)) else {
            return;
        };
        let path = file.to_string_lossy().into_owned();
        let key = (path.clone(), name.to_string());
        if self.seen.contains(&key) {
            return;
        }
        self.seen.push(key);
        let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
            note_unread(&file);
            return;
        };
        let read = |parsed: &ParsedFile| self.exported(Module::of(parsed), name, depth);
        if with_side_parsed(&path, &text, read).is_none() {
            note_unread(&file);
        }
    }

    fn exported(&mut self, module: Module, name: &str, depth: usize) {
        self.batched = self.batched || module.batches();
        if depth > MAX_DEPTH || !self.reads_batching && module.batches() {
            return;
        }
        if name == "default"
            && let Some(found) = default_value(module)
        {
            return self.found(module, &found, depth);
        }
        for statement in &module.program.body {
            match statement {
                Statement::ExportNamedDeclaration(export) => {
                    let found = export
                        .specifiers
                        .iter()
                        .find(|each| export_name(&each.exported) == Some(name));
                    if let Some(local) = found.and_then(|found| export_name(&found.local)) {
                        return self.local(module, local, depth + 1);
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let found = export
                        .specifiers
                        .iter()
                        .find(|each| export_name(&each.exported) == Some(name));
                    let local = found.and_then(|found| export_name(&found.local));
                    if let (Some(local), Some(source)) = (local, export.source.value.as_str()) {
                        return self.file(module, source, local, depth + 1);
                    }
                }
                _ => {}
            }
        }
        if let Some(found) = declared(module, name, true) {
            if let Some(found) = found {
                self.found(module, &found, depth);
            }
            return;
        }
        for statement in &module.program.body {
            let Statement::ExportAllDeclaration(export) = statement else {
                continue;
            };
            if let (None, Some(source)) = (&export.exported, export.source.value.as_str()) {
                self.file(module, source, name, depth + 1);
            }
        }
    }
}

/// Visits the function `name` stands for in `module`, when a project file declares one. Says whether the way there
/// passed a file that fills the query cache or batches lookups.
pub fn resolve(module: Module, name: &str, visit: &mut Visit) -> bool {
    let mut search = Search {
        visit,
        seen: Vec::new(),
        batched: false,
        reads_batching: false,
    };
    search.local(module, name, 0);
    search.batched
}

/// Visits the function `name` stands for in `module`, whatever its file does with the query cache.
pub fn function_named(module: Module, name: &str, visit: &mut Visit) {
    Search {
        visit,
        seen: Vec::new(),
        batched: false,
        reads_batching: true,
    }
    .local(module, name, 0);
}

/// Visits the function a module exports by default, named or not.
pub fn default_function(module: Module, visit: &mut Visit) {
    if let Some(found) = default_value(module) {
        Search {
            visit,
            seen: Vec::new(),
            batched: false,
            reads_batching: false,
        }
        .found(module, &found, 0);
    }
}
