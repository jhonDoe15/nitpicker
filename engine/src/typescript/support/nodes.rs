//! The nodes of one parsed file with their parents, and what its names stand for.
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, Program, VariableDeclarator};
use oxc_semantic::{NodeId, Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};

pub struct Nodes<'b> {
    pub semantic: Semantic<'b>,
    /// Every node, by where it starts.
    ordered: Vec<(u32, NodeId)>,
}

impl<'b> Nodes<'b> {
    pub fn of(program: &'b Program<'b>) -> Nodes<'b> {
        let built = SemanticBuilder::new().with_build_nodes(true).build(program);
        let mut ordered: Vec<(u32, NodeId)> = built
            .semantic
            .nodes()
            .iter()
            .map(|node| (node.kind().span().start, node.id()))
            .collect();
        ordered.sort_by_key(|(start, _)| *start);
        Nodes {
            semantic: built.semantic,
            ordered,
        }
    }

    /// The nodes of a piece of code.
    pub fn within(&self, region: Span) -> impl Iterator<Item = (NodeId, AstKind<'b>)> + '_ {
        let from = self.ordered.partition_point(|(start, _)| *start < region.start);
        let inside = self.ordered[from..]
            .iter()
            .take_while(move |(start, _)| *start <= region.end);
        inside
            .map(|(_, id)| (*id, self.semantic.nodes().kind(*id)))
            .filter(move |(_, kind)| kind.span().end <= region.end)
    }

    pub fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.semantic.scoping().get_reference(reference).symbol_id()
    }

    pub fn declaration(&self, symbol: SymbolId) -> AstKind<'b> {
        self.semantic
            .nodes()
            .kind(self.semantic.scoping().symbol_declaration(symbol))
    }

    pub fn declarator(&self, symbol: SymbolId) -> Option<&'b VariableDeclarator<'b>> {
        match self.declaration(symbol) {
            AstKind::VariableDeclarator(declarator) => Some(declarator),
            _ => None,
        }
    }

    /// What a plain variable is set to where it is declared.
    pub fn initializer(&self, identifier: &IdentifierReference) -> Option<&'b Expression<'b>> {
        let symbol = self
            .symbol(identifier)
            .filter(|symbol| !self.semantic.scoping().symbol_is_mutated(*symbol))?;
        let declarator = self.declarator(symbol)?;
        let plain = matches!(declarator.id, BindingPattern::BindingIdentifier(_));
        declarator.init.as_ref().filter(|_| plain)
    }

    /// The parent, past parentheses, type assertions and optional chains.
    pub fn above(&self, id: NodeId) -> (NodeId, AstKind<'b>) {
        let nodes = self.semantic.nodes();
        let mut found = nodes.parent_node(id);
        while matches!(
            found.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ChainExpression(_)
        ) {
            found = nodes.parent_node(found.id());
        }
        (found.id(), found.kind())
    }

    /// The function around a node.
    pub fn function(&self, id: NodeId) -> Option<NodeId> {
        self.semantic.nodes().ancestor_ids(id).find(|above| {
            matches!(
                self.semantic.nodes().kind(*above),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
            )
        })
    }

    /// The function that a block of code is the body of.
    pub fn owner(&self, body: Span) -> Option<NodeId> {
        self.within(body).next().and_then(|(id, _)| self.function(id))
    }

    pub fn text(&self, span: Span) -> &'b str {
        span.source_text(self.semantic.source_text())
    }

    /// The nodes that use a name, other than where it is declared.
    pub fn uses(&self, symbol: SymbolId) -> impl Iterator<Item = NodeId> + '_ {
        self.semantic
            .scoping()
            .get_resolved_references(symbol)
            .map(oxc_semantic::Reference::node_id)
    }

    /// The names a piece of code reads.
    pub fn names(&self, region: Span) -> impl Iterator<Item = SymbolId> + '_ {
        self.within(region).filter_map(|(_, kind)| match kind {
            AstKind::IdentifierReference(identifier) => self.symbol(identifier),
            _ => None,
        })
    }
}
