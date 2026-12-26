mod declarations;
mod imports;
mod paths;
mod result;
mod tested;

use super::sites::Site;
use crate::context::calls::{Call, Constant, Function};
use crate::typescript::ParsedFile;
use crate::typescript::context::module::{self, Export};
use declarations::{declared, function};
use imports::{imported, loaded};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_semantic::SymbolId;
use std::collections::HashMap;

pub enum Found {
    Call(Box<Call>, bool),
    Value(&'static str),
}

pub struct Import {
    pub source: String,
    pub imported: Option<String>,
    pub uses: Vec<(Option<String>, Found)>,
    pub built: Vec<(String, Call)>,
}

pub struct Scanned {
    pub file: String,
    pub script: bool,
    pub functions: Vec<Function>,
    pub top: HashMap<String, usize>,
    pub constants: HashMap<String, Constant>,
    pub enums: Vec<String>,
    pub exports: Vec<Export>,
    pub imports: Vec<Import>,
    pub loaded: Vec<String>,
}

fn is_unnamed_default(export: &Export) -> bool {
    matches!(export, Export::Local { exported, local } if exported == "default" && local == "default")
}

pub fn file(file: &ParsedFile, relative: &str, test: bool) -> Scanned {
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(file.program)
        .semantic;
    let site = Site {
        file,
        semantic: &semantic,
        relative,
        test,
    };
    let exports = module::of(file, relative).exports;
    let scoping = semantic.scoping();
    let mut scanned = Scanned {
        file: relative.to_string(),
        script: exports.is_empty(),
        functions: Vec::new(),
        top: HashMap::new(),
        constants: HashMap::new(),
        enums: Vec::new(),
        exports,
        imports: Vec::new(),
        loaded: Vec::new(),
    };
    let root = |symbol: Option<SymbolId>| {
        symbol.is_some_and(|symbol| scoping.symbol_scope_id(symbol) == scoping.root_scope_id())
    };
    let returns = result::Returns::of(&semantic);
    for node in semantic.nodes().iter() {
        let id = node.id();
        scanned.loaded.extend(loaded(&site, id));
        match node.kind() {
            AstKind::ExportDefaultDeclaration(export) => {
                if scanned.exports.iter().any(is_unnamed_default)
                    && let Some(value) = export.declaration.as_expression()
                    && let Expression::Identifier(local) = value.get_inner_expression()
                {
                    let local = local.name.to_string();
                    scanned.exports.retain(|export| !is_unnamed_default(export));
                    scanned.exports.push(Export::Local {
                        exported: "default".to_string(),
                        local,
                    });
                }
            }
            AstKind::TSEnumDeclaration(listed) => {
                let name = listed.id.name.to_string();
                if matches!(site.kind(semantic.nodes().parent_id(id)), AstKind::ExportDeclaration(_)) {
                    scanned.script = false;
                    scanned.exports.push(Export::Local {
                        exported: name.clone(),
                        local: name.clone(),
                    });
                }
                if root(listed.id.symbol_id.get()) {
                    scanned.enums.push(name);
                }
            }
            AstKind::VariableDeclarator(declarator) => {
                let parent = site.kind(semantic.nodes().parent_id(id));
                let fixed = matches!(parent, AstKind::VariableDeclaration(it) if it.kind.is_const());
                if let (true, BindingPattern::BindingIdentifier(name), Some(value)) =
                    (fixed, &declarator.id, &declarator.init)
                    && root(name.symbol_id.get())
                    && let Some(value) = site.constant(value)
                {
                    scanned.constants.insert(name.name.to_string(), value);
                }
            }
            AstKind::ImportDeclaration(import) => {
                scanned.script = false;
                for specifier in import.specifiers.iter().flatten() {
                    use oxc_ast::ast::ImportDeclarationSpecifier as Specifier;
                    let name = match specifier {
                        Specifier::ImportSpecifier(named) => Some(named.imported.name().to_string()),
                        Specifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                        Specifier::ImportNamespaceSpecifier(_) => None,
                    };
                    let Some(symbol) = specifier.local().symbol_id.get() else {
                        continue;
                    };
                    let Some(source) = import.source.value.as_str() else {
                        continue;
                    };
                    scanned.imports.push(imported(&site, source, name, symbol));
                }
            }
            _ => {}
        }
        let Some(found) = declared(&site, id) else { continue };
        let top = found.symbol.is_none_or(|symbol| root(Some(symbol)));
        if top {
            scanned.top.insert(found.name.clone(), scanned.functions.len());
        }
        scanned.functions.push(function(&site, &returns, found));
    }
    scanned
}
