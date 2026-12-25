//! Reads a syntax tree into the small form of `code`.
mod exports;
mod expressions;
mod functions;
mod patterns;
mod statements;

use super::types::Type;
use super::{Id, Kind, Literal, Module, Named, Node, Role, Source, Symbol};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{BindingIdentifier, IdentifierReference, TSTypeAnnotation};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::Span;

struct Builder<'s> {
    module: Module,
    scoping: &'s Scoping,
}

pub fn module(parsed: &ParsedFile) -> Module {
    let semantic = SemanticBuilder::new().build(parsed.program).semantic;
    let scoping = semantic.scoping();
    let mut module = Module {
        path: parsed.path.to_string(),
        ..Module::default()
    };
    module.symbols.extend(scoping.symbol_ids().map(|symbol| Named {
        name: scoping.symbol_name(symbol).to_string(),
        role: Role::Variable,
        sources: Vec::new(),
        uses: Vec::new(),
        assigned: Vec::new(),
        written: None,
        start: scoping.symbol_span(symbol).start,
        is_top: scoping.symbol_scope_id(symbol) == scoping.root_scope_id(),
    }));
    let mut builder = Builder { module, scoping };
    let body = builder.statements(&parsed.program.body);
    builder.module.root = builder.add(Kind::List(body), parsed.program.span);
    builder.common_exports();
    builder.finished()
}

fn annotation(written: Option<&TSTypeAnnotation>) -> Option<Type> {
    written.map(|written| super::types::read(&written.type_annotation))
}

impl Builder<'_> {
    fn add(&mut self, kind: Kind, span: Span) -> Id {
        self.module.nodes.push(Node {
            kind,
            start: span.start,
            end: span.end,
            parent: 0,
        });
        self.module.nodes.len() - 1
    }

    fn other(&mut self, span: Span) -> Id {
        self.add(Kind::Literal(Literal::Other), span)
    }

    fn finished(mut self) -> Module {
        self.module
            .nodes
            .iter_mut()
            .enumerate()
            .for_each(|(id, node)| node.parent = id);
        for id in 0..self.module.nodes.len() {
            for child in self.module.children(id) {
                self.module.nodes[child].parent = id;
            }
        }
        let alone = |(id, node): &(Id, &Node)| node.parent == *id && *id != self.module.root;
        let lost = self.module.nodes.iter().enumerate().find(alone).map(|(_, node)| node);
        debug_assert!(lost.is_none(), "lost node {lost:?}");
        self.module
    }

    fn symbol(&self, identifier: &IdentifierReference) -> Option<Symbol> {
        let reference = identifier.reference_id.get()?;
        self.scoping
            .get_reference(reference)
            .symbol_id()
            .map(oxc_semantic::SymbolId::index)
    }

    fn bound(identifier: &BindingIdentifier) -> Option<Symbol> {
        identifier.symbol_id.get().map(oxc_semantic::SymbolId::index)
    }

    fn name(&mut self, identifier: &IdentifierReference) -> Id {
        let Some(symbol) = self.symbol(identifier) else {
            return self.add(Kind::Global(identifier.name.to_string()), identifier.span);
        };
        let id = self.add(Kind::Name(symbol), identifier.span);
        self.module.symbols[symbol].uses.push(id);
        id
    }

    fn source(&mut self, symbol: Symbol, source: Source) {
        self.module.symbols[symbol].sources.push(source);
    }
}
