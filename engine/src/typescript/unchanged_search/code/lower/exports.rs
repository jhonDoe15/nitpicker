//! What a module imports and exports.
use super::super::{Export, Id, Key, Kind, Role};
use super::Builder;
use crate::typescript::row_fetches::find::export_name;
use oxc_ast::ast::{Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind, ImportDeclaration, Statement};
use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName};
use oxc_span::GetSpan;

fn text(name: &ModuleExportName) -> String {
    export_name(name).unwrap_or_default().to_string()
}

impl Builder<'_> {
    fn export(&mut self, name: String, export: Export) {
        self.module.exports.insert(name, export);
    }

    fn top(&self, name: &str) -> Option<usize> {
        self.scoping
            .get_root_binding(name.into())
            .map(oxc_semantic::SymbolId::index)
    }

    pub fn default_export(&mut self, export: &ExportDefaultDeclaration) -> Id {
        let id = match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                let node = self.function(function, None);
                let symbol = function.id.as_ref().and_then(Self::bound);
                if let (Some(symbol), Kind::Function(index)) = (symbol, &self.module.nodes[node].kind) {
                    self.module.symbols[symbol].role = Role::Function(*index);
                }
                node
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => self.class(class),
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => return self.nothing(export.span),
            other => match other.as_expression() {
                Some(value) => self.expression(value),
                None => return self.nothing(export.span),
            },
        };
        self.export("default".to_string(), Export::Value(id));
        id
    }

    pub fn exported(&mut self, declaration: &Declaration) -> Id {
        let id = self.declaration(declaration);
        let names: Vec<String> = match declaration {
            Declaration::VariableDeclaration(variables) => {
                let each = variables
                    .declarations
                    .iter()
                    .flat_map(|each| each.id.get_binding_identifiers());
                each.map(|name| name.name.to_string()).collect()
            }
            other => other.id().iter().map(|name| name.name.to_string()).collect(),
        };
        for name in names {
            if let Some(symbol) = self.top(&name) {
                self.export(name, Export::Symbol(symbol));
            }
        }
        id
    }

    fn import(&mut self, import: &ImportDeclaration) {
        let Some(source) = import.source.value.as_str() else {
            return;
        };
        for specifier in import.specifiers.iter().flatten() {
            let name = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => Some(text(&named.imported)),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
            };
            let local = specifier.local();
            self.module
                .imports
                .insert(local.name.to_string(), (source.to_string(), name.clone()));
            if let Some(symbol) = Self::bound(local) {
                self.module.symbols[symbol].role = Role::Import(source.to_string(), name);
            }
        }
    }

    /// Statements that only link modules.
    pub fn linked(&mut self, statement: &Statement) -> Id {
        match statement {
            Statement::ImportDeclaration(import) => self.import(import),
            Statement::ExportNamedDeclaration(export) => {
                for each in &export.specifiers {
                    let (local, exported) = (text(&each.local), text(&each.exported));
                    let known = self.module.imports.get(&local).cloned();
                    if let Some((source, name)) = known {
                        self.export(exported, Export::From(source, name));
                    } else if let Some(symbol) = self.top(&local) {
                        self.export(exported, Export::Symbol(symbol));
                    }
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let Some(source) = export.source.value.as_str() else {
                    return self.nothing(export.span);
                };
                for each in &export.specifiers {
                    self.export(
                        text(&each.exported),
                        Export::From(source.to_string(), Some(text(&each.local))),
                    );
                }
            }
            Statement::ExportAllDeclaration(export) => {
                let Some(source) = export.source.value.as_str() else {
                    return self.nothing(export.span);
                };
                match &export.exported {
                    Some(name) => self.export(text(name), Export::From(source.to_string(), None)),
                    None => self.module.stars.push(source.to_string()),
                }
            }
            Statement::TSExportAssignment(export) => {
                let id = self.expression(&export.expression);
                self.export("default".to_string(), Export::Value(id));
                return id;
            }
            _ => {}
        }
        self.nothing(statement.span())
    }

    /// `module.exports = { below }`, `exports.below = below` and `module.exports.below = below`.
    pub fn common_exports(&mut self) {
        let is_module = |builder: &Self, id: Id| match builder.module.kind(id) {
            Kind::Global(name) => name == "exports",
            Kind::Member { object, name } => {
                name == "exports" && matches!(builder.module.kind(*object), Kind::Global(name) if name == "module")
            }
            _ => false,
        };
        let mut found = Vec::new();
        for node in &self.module.nodes {
            let Kind::Assign { target, value, .. } = node.kind else {
                continue;
            };
            if is_module(self, target) {
                found.push(("default".to_string(), value));
                if let Kind::Object(entries) = self.module.kind(value) {
                    found.extend(entries.iter().filter_map(|(key, value)| match key {
                        Key::Name(name) => Some((name.clone(), *value)),
                        _ => None,
                    }));
                }
            } else if let Kind::Member { object, name } = self.module.kind(target)
                && is_module(self, *object)
            {
                found.push((name.clone(), value));
            }
        }
        for (name, value) in found {
            self.module.exports.entry(name).or_insert(Export::Value(value));
        }
    }
}
