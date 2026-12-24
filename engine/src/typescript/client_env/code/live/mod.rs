//! The code of a module that runs in the browser: everything in a client module, and in a module that one imports only
//! what the imported names depend on.
mod exports;
mod scan;
mod values;

use super::super::apps::App;
use super::guards::is_server_only;
use super::lookups::{element, parameter, uses};
use super::module::{Module, export_name, literal};
use super::reads::{
    Kind, has_stand_in, key_text, member_read, pattern_reads, property_read, template_read, whole_read,
};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters,
    ObjectExpression, ObjectPropertyKind, Statement,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

/// A call that hands a public variable's name to a function: `read('NEXT_PUBLIC_API')`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Asked {
    pub file: String,
    pub place: (usize, usize),
    pub name: String,
    pub argument: usize,
}

/// A name of a module, the members read from it, and the call that hands it a variable name.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Want {
    /// `None` stands for the whole module.
    pub name: Option<String>,
    pub members: Vec<String>,
    pub asked: Option<Asked>,
}

pub struct Found {
    pub file: String,
    pub place: (usize, usize),
    pub kind: Kind,
}

pub struct Live<'m, 'b> {
    pub module: &'m Module<'b>,
    pub app: &'m App,
    pub found: Vec<Found>,
    /// Module names, as written, and what is wanted from them.
    pub next: Vec<(String, Want)>,
    whole: bool,
    seen: HashSet<(u32, Want)>,
    regions: Vec<(Span, bool)>,
}

impl<'m, 'b> Live<'m, 'b> {
    pub fn of(module: &'m Module<'b>, app: &'m App, want: &Want) -> Live<'m, 'b> {
        let whole = want.name.is_none();
        let mut live =
            Live { module, app, found: Vec::new(), next: Vec::new(), whole, seen: HashSet::new(), regions: Vec::new() };
        match &want.name {
            Some(name) => live.export(name, want),
            None => live.regions.push((module.parsed.program.span, false)),
        }
        let mut done = HashSet::new();
        while let Some((span, evaluated)) = live.regions.pop() {
            if done.insert(span) {
                live.scan(span, evaluated);
            }
        }
        live
    }

    pub(super) fn report(&mut self, (kind, span): (Kind, Span)) {
        if !self.whole && matches!(kind, Kind::Private(_)) && has_stand_in(self.module, span) {
            return;
        }
        let (file, place) = (self.module.parsed.path.to_string(), self.module.place(span));
        self.found.push(Found { file, place, kind });
    }

    /// Whatever a name of the module stands for.
    pub fn symbol(&mut self, symbol: SymbolId, want: &Want) {
        let declared = self.module.semantic.scoping().symbol_declaration(symbol);
        let want = Want { name: None, ..want.clone() };
        if !self.seen.insert((self.module.semantic.scoping().symbol_span(symbol).start, want.clone())) {
            return;
        }
        match self.module.declaration(symbol) {
            AstKind::Function(function) => self.function(function.span, &function.params, &want),
            AstKind::VariableDeclarator(declarator) => {
                let Some(init) = &declarator.init else { return };
                match &declarator.id {
                    BindingPattern::BindingIdentifier(_) => self.value(init, &want),
                    BindingPattern::ObjectPattern(pattern) => {
                        let bound = |value: &BindingPattern| match value {
                            BindingPattern::AssignmentPattern(with_default) => {
                                with_default.left.get_binding_identifier().and_then(|id| id.symbol_id.get())
                            }
                            other => other.get_binding_identifier().and_then(|id| id.symbol_id.get()),
                        };
                        let Some(property) = pattern.properties.iter().find(|each| bound(&each.value) == Some(symbol))
                        else {
                            return;
                        };
                        if self.module.is_env(init) {
                            if let Some(read) =
                                property_read(self.app, property).filter(|_| !is_server_only(self.module, declared))
                            {
                                self.report(read);
                            }
                        } else if let Some(key) = key_text(&property.key) {
                            let members = std::iter::once(key).chain(want.members.iter().cloned()).collect();
                            self.value(init, &Want { members, ..want });
                        }
                    }
                    _ => {}
                }
            }
            AstKind::ImportSpecifier(specifier) if !specifier.import_kind.is_type() => {
                if let Some(name) = export_name(&specifier.imported) {
                    self.import(declared, name.to_string(), want);
                }
            }
            AstKind::ImportDefaultSpecifier(_) => self.import(declared, "default".to_string(), want),
            AstKind::ImportNamespaceSpecifier(_) if !want.members.is_empty() => {
                let mut members = want.members.clone();
                let name = members.remove(0);
                self.import(declared, name, Want { members, ..want });
            }
            _ => {}
        }
    }

    fn import(&mut self, specifier: NodeId, name: String, want: Want) {
        let AstKind::ImportDeclaration(import) = self.module.semantic.nodes().parent_kind(specifier) else { return };
        if let (false, Some(source)) = (import.import_kind.is_type(), import.source.value.as_str()) {
            self.next.push((source.to_string(), Want { name: Some(name), ..want }));
        }
    }

    pub fn function(&mut self, span: Span, params: &'b FormalParameters<'b>, want: &Want) {
        self.regions.push((span, false));
        let Some(asked) = &want.asked else { return };
        let mut symbols: Vec<SymbolId> = parameter(params, asked.argument).into_iter().collect();
        let mut at = 0;
        while let Some(symbol) = symbols.get(at).copied() {
            at += 1;
            for id in uses(self.module, symbol).into_iter().filter(|id| !is_server_only(self.module, *id)) {
                self.looked_up(id, asked);
                symbols.extend(element(self.module, id).filter(|found| !symbols.contains(found)));
            }
        }
    }
}
