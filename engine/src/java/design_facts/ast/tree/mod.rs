mod children;
mod kinds;

use crate::engine::source::SourceFile;
pub(in crate::java::design_facts) use kinds::*;
use tree_sitter::Node;

pub(in crate::java::design_facts) struct J<'t> {
    pub kind: Kind,
    pub unit: usize,
    pub node: Node<'t>,
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

pub(in crate::java::design_facts) struct Ast<'t> {
    pub sources: &'t [SourceFile],
    pub nodes: Vec<J<'t>>,
}

impl<'t> Ast<'t> {
    pub(in crate::java::design_facts) fn new(sources: &'t [SourceFile]) -> Ast<'t> {
        Ast {
            sources,
            nodes: Vec::new(),
        }
    }

    pub(in crate::java::design_facts) fn at(&self, id: Id) -> &J<'t> {
        &self.nodes[id as usize]
    }

    pub(in crate::java::design_facts) fn kind(&self, id: Id) -> &Kind {
        &self.nodes[id as usize].kind
    }

    pub(in crate::java::design_facts) fn class(&self, id: Id) -> &Class {
        match self.kind(id) {
            Kind::Class(class) => class,
            _ => unreachable!("a class"),
        }
    }

    pub(in crate::java::design_facts) fn method(&self, id: Id) -> &Method {
        match self.kind(id) {
            Kind::Method(method) => method,
            _ => unreachable!("a method"),
        }
    }

    pub(in crate::java::design_facts) fn variable(&self, id: Id) -> &Variable {
        match self.kind(id) {
            Kind::Variable(variable) => variable,
            _ => unreachable!("a variable"),
        }
    }

    pub(in crate::java::design_facts) fn unparen(&self, mut id: Id) -> Id {
        while let Kind::Parens(inner) = self.kind(id) {
            id = *inner;
        }
        id
    }

    /// Without parentheses and casts.
    pub(in crate::java::design_facts) fn unwrap(&self, id: Id) -> Id {
        let mut current = self.unparen(id);
        while let Kind::Cast(_, operand) = self.kind(current) {
            current = self.unparen(*operand);
        }
        current
    }
}
