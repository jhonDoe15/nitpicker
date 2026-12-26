//! The code of a module that runs in the browser: everything in a client module, and in a module that one imports only
//! what the imported names depend on.
mod classes;
mod exports;
mod handed;
mod scan;
mod values;

use super::super::apps::names::Source;
use super::super::apps::{App, Bundler};
use super::guards::fallbacks::{has_own_path, has_stand_in, is_replaced};
use super::guards::is_server_only;
use super::lookups::{bound, element, parameter, uses};
use super::module::Module;
use super::reads::{Kind, Read, key_text, property_read};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, FormalParameters};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::Span;
use std::collections::HashSet;

/// A value read deeper than this inside itself is a circle.
const MAX_MEMBERS: usize = 8;

/// What a call hands to a function.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Handed {
    /// The name of a variable, as in `read('NEXT_PUBLIC_API')`.
    Name(String),
    /// The environment object, without the names that the caller writes out itself.
    Environment(Vec<String>),
    /// The environment object, to be checked by a schema.
    Schema(Vec<String>),
}

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Asked {
    pub file: String,
    pub place: (usize, usize),
    pub argument: usize,
    pub handed: Handed,
}

/// A name of a module, the members read from it, and how the code that wants it uses it.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Want {
    /// `None` stands for the whole module.
    pub name: Option<String>,
    pub members: Vec<String>,
    pub asked: Option<Asked>,
    pub arguments: Option<usize>,
    /// Where a member of the name is read, in case the name turns out to be the environment.
    pub reader: Option<(String, (usize, usize))>,
    /// The module is imported for what its statements do.
    pub is_effect: bool,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Found {
    pub file: String,
    pub place: (usize, usize),
    pub name: String,
    pub kind: Kind,
    pub source: Source,
}

pub struct Live<'m, 'b> {
    pub module: &'m Module<'b>,
    pub app: &'m App,
    pub found: Vec<Found>,
    /// Module names, as written, and what is wanted from them.
    pub next: Vec<(String, Want)>,
    /// The module itself has what was wanted, rather than only passing it through.
    pub is_used: bool,
    whole: bool,
    is_effect: bool,
    seen: HashSet<(u32, Want)>,
    regions: Vec<(Span, bool)>,
}

impl<'m, 'b> Live<'m, 'b> {
    pub fn of(module: &'m Module<'b>, app: &'m App, want: &Want) -> Live<'m, 'b> {
        let whole = want.name.is_none() && !want.is_effect;
        let mut live = Live {
            module,
            app,
            found: Vec::new(),
            next: Vec::new(),
            is_used: whole || want.is_effect,
            whole,
            is_effect: want.is_effect,
            seen: HashSet::new(),
            regions: Vec::new(),
        };
        match &want.name {
            Some(name) => live.export(name, want),
            None if want.is_effect => live.effects(),
            None => live.regions.push((module.parsed.program.span, false)),
        }
        let mut done = HashSet::new();
        while let Some((span, evaluated)) = live.regions.pop() {
            if done.insert((span, evaluated)) {
                live.scan(span, evaluated);
            }
        }
        live
    }

    /// The browser runs this piece of code.
    pub fn runs(&mut self, span: Span) {
        self.regions.push((span, false));
    }

    pub(super) fn report(&mut self, read: Read) {
        let is_private = read.kind == Kind::Private;
        let settled = is_replaced(self.module, read.span)
            || read.source == Source::Process && has_own_path(self.module, read.span)
            || !self.whole && has_stand_in(self.module, read.span);
        if settled && is_private {
            return;
        }
        let place = self.module.parsed.place(read.span);
        self.add(
            self.module.parsed.path.to_string(),
            place,
            read.name,
            read.kind,
            read.source,
        );
    }

    pub(super) fn add(&mut self, file: String, place: (usize, usize), name: String, kind: Kind, source: Source) {
        self.found.push(Found {
            file,
            place,
            name,
            kind,
            source,
        });
    }

    /// Whatever a name of the module stands for.
    pub fn symbol(&mut self, symbol: SymbolId, want: &Want) {
        let declared = self.module.semantic.scoping().symbol_declaration(symbol);
        let want = Want {
            name: None,
            is_effect: false,
            ..want.clone()
        };
        if want.members.len() > MAX_MEMBERS {
            return;
        }
        if !self
            .seen
            .insert((self.module.semantic.scoping().symbol_span(symbol).start, want.clone()))
        {
            return;
        }
        match self.module.declaration(symbol) {
            AstKind::Function(function) => self.function(function.span, &function.params, &want),
            AstKind::Class(class) => self.class(class, &want),
            AstKind::VariableDeclarator(declarator) => {
                let Some(init) = &declarator.init else { return };
                let is_mutated = self.module.semantic.scoping().symbol_is_mutated(symbol);
                let want = Want {
                    reader: want.reader.clone().filter(|_| !is_mutated),
                    ..want
                };
                match &declarator.id {
                    BindingPattern::BindingIdentifier(_) => self.value(init, &want),
                    BindingPattern::ObjectPattern(pattern) => {
                        let Some(property) = pattern
                            .properties
                            .iter()
                            .find(|each| bound(&each.value) == Some(symbol))
                        else {
                            return;
                        };
                        if let Some(env) = self.module.env(init) {
                            let read = property_read(self.module, self.app, env, property);
                            if let Some(read) = read.filter(|_| !is_server_only(self.module, declared)) {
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
            AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_) => {
                if let Some((source, name)) = self.module.imported(symbol) {
                    self.import(
                        declared,
                        source,
                        Want {
                            name: Some(name),
                            ..want
                        },
                    );
                }
            }
            AstKind::ImportNamespaceSpecifier(_) if !want.members.is_empty() => {
                if let Some((source, _)) = self.module.imported(symbol) {
                    let mut members = want.members.clone();
                    let name = Some(members.remove(0));
                    self.import(declared, source, Want { name, members, ..want });
                }
            }
            _ => {}
        }
    }

    fn import(&mut self, specifier: NodeId, source: &str, want: Want) {
        let AstKind::ImportDeclaration(import) = self.module.semantic.nodes().parent_kind(specifier) else {
            return;
        };
        if !self.module.is_type_import(import) {
            self.next.push((source.to_string(), want));
        }
    }

    pub fn function(&mut self, span: Span, params: &'b FormalParameters<'b>, want: &Want) {
        self.regions.push((span, false));
        if !want.members.is_empty() {
            self.returned(span, want);
        }
        if let Some(given) = want.arguments {
            self.defaults(params, given);
        }
        let Some(asked) = &want.asked else { return };
        if let Handed::Environment(own) = &asked.handed {
            return self.handed_in(params, asked, own);
        }
        let Some(first) = parameter(params, asked.argument) else {
            return;
        };
        match &asked.handed {
            Handed::Name(name) => {
                let mut symbols = vec![first];
                let mut at = 0;
                while let Some(symbol) = symbols.get(at).copied() {
                    at += 1;
                    for id in uses(self.module, symbol)
                        .into_iter()
                        .filter(|id| !is_server_only(self.module, *id))
                    {
                        self.looked_up(id, asked, name);
                        symbols.extend(element(self.module, id).filter(|found| !symbols.contains(found)));
                    }
                }
            }
            Handed::Environment(_) | Handed::Schema(_) => {}
        }
    }

    /// Reports the names that are read from a copy of the environment, or from the object handed on.
    pub(super) fn report_environment(&mut self, names: Vec<String>, own: &[String], file: &str, place: (usize, usize)) {
        if self.app.bundler != Bundler::Next {
            return;
        }
        for name in names {
            let is_missing = self.app.is_public(&name) || self.app.is_left_out(&name, Source::Process);
            if is_missing && !own.contains(&name) {
                self.add(file.to_string(), place, name, Kind::Handed, Source::Process);
            }
        }
    }
}
