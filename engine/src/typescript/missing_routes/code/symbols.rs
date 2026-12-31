use super::expression::{key_name, member};
use super::lower::Lowering;
use super::{Binding, Expr};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, ImportDeclarationSpecifier, VariableDeclarator};
use oxc_semantic::{NodeId, SymbolId};

fn declares(pattern: &BindingPattern, symbol: SymbolId) -> bool {
    matches!(pattern, BindingPattern::BindingIdentifier(name) if name.symbol_id.get() == Some(symbol))
}

impl<'b> Lowering<'b> {
    pub(super) fn symbol(&mut self, symbol: SymbolId) -> Expr {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        match self.nodes.declaration(symbol) {
            AstKind::FormalParameter(_) => self.parameter(declared, symbol, false),
            AstKind::FormalParameterRest(_) => self.parameter(declared, symbol, true),
            _ => Expr::Var(self.binding(symbol)),
        }
    }

    fn parameter(&mut self, declared: NodeId, symbol: SymbolId, is_rest: bool) -> Expr {
        let nodes = self.nodes.semantic.nodes();
        let Some(owner) = nodes
            .ancestor_ids(declared)
            .find(|above| self.functions.contains_key(above))
        else {
            return Expr::Unknown;
        };
        let params = match nodes.kind(owner) {
            AstKind::Function(function) => &function.params,
            AstKind::ArrowFunctionExpression(arrow) => &arrow.params,
            _ => return Expr::Unknown,
        };
        if self.nodes.semantic.scoping().symbol_is_mutated(symbol) {
            return Expr::Unknown;
        }
        let function = self.functions[&owner];
        let is_it = |pattern: &BindingPattern| declares(pattern, symbol);
        match is_rest {
            true => Expr::Rest(function, params.items.len()),
            false => match params.items.iter().position(|param| is_it(&param.pattern)) {
                Some(index) => Expr::Param(function, index),
                None => self.destructured(symbol),
            },
        }
    }

    fn destructured(&mut self, symbol: SymbolId) -> Expr {
        if let Some(index) = self.bound.get(&symbol) {
            return Expr::Var(*index);
        }
        let name = self.nodes.semantic.scoping().symbol_name(symbol).to_string();
        let index = self.module.bindings.len();
        self.module.bindings.push(Binding {
            name,
            value: Expr::Unknown,
            is_changed: false,
        });
        self.bound.insert(symbol, index);
        Expr::Var(index)
    }

    pub(super) fn binding(&mut self, symbol: SymbolId) -> usize {
        if let Some(index) = self.bound.get(&symbol) {
            return *index;
        }
        let index = self.module.bindings.len();
        let name = self.nodes.semantic.scoping().symbol_name(symbol).to_string();
        let is_changed = self.nodes.semantic.scoping().symbol_is_mutated(symbol);
        self.module.bindings.push(Binding {
            name,
            value: Expr::Unknown,
            is_changed,
        });
        self.bound.insert(symbol, index);
        let value = self.declared(symbol);
        self.module.bindings[index].value = value;
        index
    }

    fn declared(&mut self, symbol: SymbolId) -> Expr {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        match self.nodes.declaration(symbol) {
            AstKind::VariableDeclarator(declarator) => self.declarator(declarator, symbol),
            AstKind::Function(function) => self.function_at(function.span),
            AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
                self.imported(declared, symbol)
            }
            _ => Expr::Unknown,
        }
    }

    fn declarator(&mut self, declarator: &'b VariableDeclarator<'b>, symbol: SymbolId) -> Expr {
        let Some(init) = &declarator.init else {
            return Expr::Unknown;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(_) => self.expression(init),
            BindingPattern::ObjectPattern(pattern) => {
                let found = pattern.properties.iter().find(|property| {
                    property
                        .value
                        .get_binding_identifiers()
                        .iter()
                        .any(|name| name.symbol_id.get() == Some(symbol))
                });
                match found.and_then(|property| key_name(&property.key)) {
                    Some(name) => member(self.expression(init), &name),
                    None => Expr::Unknown,
                }
            }
            _ => Expr::Unknown,
        }
    }

    fn imported(&mut self, specifier: NodeId, symbol: SymbolId) -> Expr {
        let nodes = self.nodes.semantic.nodes();
        let above = nodes.ancestor_ids(specifier).find_map(|above| match nodes.kind(above) {
            AstKind::ImportDeclaration(import) => Some(import),
            _ => None,
        });
        let Some(import) = above else { return Expr::Unknown };
        let Some(source) = import.source.value.as_str() else {
            return Expr::Unknown;
        };
        let name = import
            .specifiers
            .iter()
            .flatten()
            .find(|each| each.local().symbol_id.get() == Some(symbol));
        let name = match name {
            Some(ImportDeclarationSpecifier::ImportSpecifier(named)) => named.imported.name().to_string(),
            Some(ImportDeclarationSpecifier::ImportDefaultSpecifier(_)) => "default".to_string(),
            _ => "*".to_string(),
        };
        Expr::Import(source.to_string(), name)
    }
}
