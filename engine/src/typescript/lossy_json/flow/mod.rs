//! Where a value goes, and whether anything there needs a member to be what its type says.
mod builds;
mod calls;
pub mod names;
mod places;
mod returns;

use crate::typescript::lossy_json::project::File;
use crate::typescript::lossy_json::types::METHOD;
use oxc_ast::AstKind;
use oxc_ast::ast::BindingPattern;
use oxc_semantic::{NodeId, SymbolId};
use std::cell::RefCell;
use std::collections::HashSet;

const MAX_FRAMES: usize = 5;
const MAX_STEPS: usize = 4000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Use {
    Silent,
    Needed,
    /// The member is written again in place, so every later use has the real thing.
    Written,
}

/// Every one of the uses, where a write settles it.
pub fn all(uses: impl IntoIterator<Item = Use>) -> Use {
    uses.into_iter().max().unwrap_or(Use::Silent)
}

/// A name of a file, the call it is read for, and the path to the member.
type Visit = (String, usize, u32, Vec<String>);

/// What one search through the code has looked at.
#[derive(Default)]
pub struct Trail {
    seen: RefCell<HashSet<Visit>>,
    steps: RefCell<usize>,
}

impl Trail {
    fn step(&self) -> bool {
        let mut steps = self.steps.borrow_mut();
        *steps += 1;
        *steps < MAX_STEPS
    }
}

#[derive(Clone, Copy)]
pub struct Flow<'f, 'b> {
    pub file: &'f File<'b>,
    pub trail: &'f Trail,
    pub kind: &'static str,
    /// The value is a copy made through JSON of one that held the real things, so a `Set` is an empty object.
    pub copied: bool,
    /// The function that was entered through a parameter, and where its results are collected.
    pub frame: Option<(NodeId, &'f RefCell<Vec<Vec<String>>>)>,
    pub depth: usize,
    /// The call the frame was entered from, so that each call of a function gets its results.
    pub via: u32,
}

impl<'f, 'b> Flow<'f, 'b> {
    pub fn new(file: &'f File<'b>, trail: &'f Trail, kind: &'static str, copied: bool) -> Flow<'f, 'b> {
        Flow {
            file,
            trail,
            kind,
            copied,
            frame: None,
            depth: 0,
            via: 0,
        }
    }

    /// The value is handed to code that is not followed.
    pub fn gone(&self) -> Use {
        if self.kind == METHOD { Use::Silent } else { Use::Needed }
    }

    /// Every use of a name.
    pub fn binding(&self, symbol: SymbolId, path: &[String]) -> Use {
        let declared = self.file.nodes.semantic.scoping().symbol_declaration(symbol);
        let key = (
            self.file.module.path.to_string(),
            symbol.index(),
            self.via,
            path.to_vec(),
        );
        if !self.trail.seen.borrow_mut().insert(key) {
            return Use::Silent;
        }
        let scoping = self.file.nodes.semantic.scoping();
        let reads = scoping
            .get_resolved_references(symbol)
            .filter(|reference| reference.is_read());
        let exported = self.is_exported_variable(declared).then(|| self.gone());
        all(exported
            .into_iter()
            .chain(reads.map(|reference| self.node(reference.node_id(), path))))
    }

    fn is_exported_variable(&self, declared: NodeId) -> bool {
        let nodes = self.file.nodes.semantic.nodes();
        let variable = matches!(nodes.kind(declared), AstKind::VariableDeclarator(_));
        let holder = nodes.parent_node(nodes.parent_id(declared));
        variable && matches!(holder.kind(), AstKind::ExportDeclaration(_))
    }

    /// The value is bound to a pattern.
    pub fn pattern(&self, pattern: &'b BindingPattern<'b>, path: &[String]) -> Use {
        match pattern {
            BindingPattern::BindingIdentifier(name) => match name.symbol_id.get() {
                Some(symbol) => self.binding(symbol, path),
                None => self.gone(),
            },
            BindingPattern::AssignmentPattern(inner) => self.pattern(&inner.left, path),
            BindingPattern::ObjectPattern(object) => {
                let Some((first, rest)) = path.split_first() else {
                    return self.gone();
                };
                let named = object
                    .properties
                    .iter()
                    .find(|property| property.key.is_specific_static_name(first));
                match (named, &object.rest) {
                    (Some(property), _) => self.pattern(&property.value, rest),
                    (None, Some(others)) => self.pattern(&others.argument, path),
                    (None, None) => Use::Silent,
                }
            }
            BindingPattern::ArrayPattern(array) => {
                let elements = array.elements.iter().flatten();
                let rest = array.rest.iter().map(|rest| &rest.argument);
                all(elements.chain(rest).map(|each| self.pattern(each, path)))
            }
        }
    }

    /// The node holds the value, and `path` leads from it to the member.
    pub fn node(&self, id: NodeId, path: &[String]) -> Use {
        if !self.trail.step() {
            return self.gone();
        }
        let nodes = self.file.nodes.semantic.nodes();
        let mut child = id;
        let mut parent = nodes.parent_node(id);
        while matches!(
            parent.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ChainExpression(_)
                | AstKind::AwaitExpression(_)
        ) {
            child = parent.id();
            parent = nodes.parent_node(child);
        }
        self.place(child, parent.id(), parent.kind(), path)
    }
}
