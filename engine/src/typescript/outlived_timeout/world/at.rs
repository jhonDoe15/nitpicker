//! A place in a parsed file, and how to move from it.
use crate::typescript::ParsedFile;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::node::GetNodeId;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

pub struct File<'w> {
    pub number: usize,
    pub path: PathBuf,
    pub parsed: ParsedFile<'w>,
    pub nodes: Nodes<'w>,
    /// Whether its text names a package that ends a wait.
    pub names_package: bool,
}

/// A node of a file.
#[derive(Clone, Copy)]
pub struct At<'w> {
    pub file: &'w File<'w>,
    pub id: NodeId,
}

/// A variable of a file.
#[derive(Clone, Copy)]
pub struct Name<'w> {
    pub file: &'w File<'w>,
    pub symbol: SymbolId,
}

impl PartialEq for At<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}
impl Eq for At<'_> {}
impl Hash for At<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}
impl PartialEq for Name<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.file.number == other.file.number && self.symbol == other.symbol
    }
}
impl Eq for Name<'_> {}

impl std::fmt::Debug for Name<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.text())
    }
}

impl<'w> Name<'w> {
    pub fn is_mutated(self) -> bool {
        self.file.nodes.semantic.scoping().symbol_is_mutated(self.symbol)
    }

    pub fn text(self) -> &'w str {
        self.file.nodes.semantic.scoping().symbol_name(self.symbol)
    }

    pub fn declaration(self) -> At<'w> {
        let id = self.file.nodes.semantic.scoping().symbol_declaration(self.symbol);
        At { file: self.file, id }
    }

    pub fn uses(self) -> Vec<At<'w>> {
        self.file
            .nodes
            .uses(self.symbol)
            .map(|id| At { file: self.file, id })
            .collect()
    }
}

impl<'w> At<'w> {
    pub fn key(self) -> (usize, usize) {
        (self.file.number, self.id.index())
    }

    pub fn kind(self) -> AstKind<'w> {
        self.file.nodes.semantic.nodes().kind(self.id)
    }

    pub fn to(self, node: &impl GetNodeId) -> At<'w> {
        At {
            file: self.file,
            id: node.node_id(),
        }
    }

    pub fn span(self) -> Span {
        self.kind().span()
    }

    pub fn text(self) -> &'w str {
        self.file.nodes.text(self.span())
    }

    pub fn holds(self, inner: At) -> bool {
        self.file.number == inner.file.number && self.span().contains_inclusive(inner.span())
    }

    pub fn parent(self) -> At<'w> {
        At {
            file: self.file,
            id: self.file.nodes.semantic.nodes().parent_id(self.id),
        }
    }

    pub fn ancestors(self) -> impl Iterator<Item = At<'w>> {
        self.file
            .nodes
            .semantic
            .nodes()
            .ancestor_ids(self.id)
            .map(move |id| At { file: self.file, id })
    }

    /// The parent, past parentheses, type assertions and optional chains.
    pub fn up(self) -> At<'w> {
        At {
            file: self.file,
            id: self.file.nodes.above(self.id).0,
        }
    }

    /// The function around this place, not itself.
    pub fn function(self) -> Option<At<'w>> {
        self.file.nodes.function(self.id).map(|id| At { file: self.file, id })
    }

    /// The expression inside parentheses, type assertions and optional chains.
    pub fn bare(self) -> At<'w> {
        match self.kind() {
            AstKind::ParenthesizedExpression(it) => self.to(&it.expression).bare(),
            AstKind::TSAsExpression(it) => self.to(&it.expression).bare(),
            AstKind::TSSatisfiesExpression(it) => self.to(&it.expression).bare(),
            AstKind::TSNonNullExpression(it) => self.to(&it.expression).bare(),
            AstKind::TSTypeAssertion(it) => self.to(&it.expression).bare(),
            AstKind::ChainExpression(it) => self.to(&it.expression).bare(),
            _ => self,
        }
    }

    /// `bare`, and past `await`.
    pub fn awaited(self) -> At<'w> {
        match self.bare().kind() {
            AstKind::AwaitExpression(it) => self.to(&it.argument).awaited(),
            _ => self.bare(),
        }
    }

    /// This node and every node in it, in source order.
    pub fn all(self) -> impl Iterator<Item = At<'w>> {
        self.file
            .nodes
            .within(self.span())
            .map(move |(id, _)| At { file: self.file, id })
    }

    /// The nodes in it that no other function runs. For a function, the nodes of its body.
    pub fn own(self) -> impl Iterator<Item = At<'w>> {
        let mut skipped = 0;
        self.all().filter(move |inner| {
            if inner.span().start < skipped && inner.span().end <= skipped {
                return false;
            }
            if *inner != self && inner.is_function() {
                skipped = inner.span().end;
            }
            true
        })
    }

    pub fn is_function(self) -> bool {
        matches!(self.kind(), AstKind::Function(_) | AstKind::ArrowFunctionExpression(_))
    }

    /// The variable that a name stands for.
    pub fn name(self) -> Option<Name<'w>> {
        let symbol = match self.kind() {
            AstKind::IdentifierReference(it) => self.file.nodes.symbol(it),
            AstKind::BindingIdentifier(it) => it.symbol_id.get(),
            _ => None,
        };
        symbol.map(|symbol| Name {
            file: self.file,
            symbol,
        })
    }

    /// The variables that a piece of code reads.
    pub fn names(self) -> Vec<Name<'w>> {
        self.all()
            .filter(|inner| inner.is_name())
            .filter_map(At::name)
            .collect()
    }

    pub fn reads(self, name: Name) -> bool {
        self.file.number == name.file.number && self.names().contains(&name)
    }

    /// What a call calls.
    pub fn callee(self) -> Option<At<'w>> {
        match self.kind() {
            AstKind::CallExpression(it) => Some(self.to(&it.callee).bare()),
            AstKind::NewExpression(it) => Some(self.to(&it.callee).bare()),
            AstKind::TaggedTemplateExpression(it) => Some(self.to(&it.tag).bare()),
            _ => None,
        }
    }

    fn handed(self) -> &'w [Argument<'w>] {
        match self.kind() {
            AstKind::CallExpression(it) => &it.arguments,
            AstKind::NewExpression(it) => &it.arguments,
            _ => &[],
        }
    }

    pub fn arguments(self) -> Vec<At<'w>> {
        self.handed().iter().map(|argument| self.to(argument).bare()).collect()
    }

    pub fn argument(self, index: usize) -> Option<At<'w>> {
        self.handed().get(index).map(|argument| self.to(argument).bare())
    }

    /// The object and the name of `object.name`.
    pub fn member(self) -> Option<(At<'w>, &'w str)> {
        match self.kind() {
            AstKind::StaticMemberExpression(it) => Some((self.to(&it.object).bare(), it.property.name.as_str())),
            AstKind::PrivateFieldExpression(it) => Some((self.to(&it.object).bare(), it.field.name.as_str())),
            AstKind::ComputedMemberExpression(it) => match &it.expression {
                Expression::StringLiteral(name) => {
                    Some((self.to(&it.object).bare(), name.value.as_str().unwrap_or_default()))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The last name of what is called: `send` of `this.mails.send(..)`.
    pub fn called(self) -> &'w str {
        let Some(callee) = self.callee() else { return "" };
        match callee.kind() {
            AstKind::IdentifierReference(it) => it.name.as_str(),
            _ => callee.member().map_or("", |(_, name)| name),
        }
    }

    /// The statements of a function's body, or its only expression.
    pub fn body(self) -> Option<At<'w>> {
        match self.kind() {
            AstKind::Function(it) => it.body.as_ref().map(|body| self.to(&**body)),
            AstKind::ArrowFunctionExpression(it) => Some(self.to(&it.body)),
            _ => None,
        }
    }

    pub fn parameters(self) -> Vec<At<'w>> {
        match self.kind() {
            AstKind::Function(it) => it.params.items.iter().map(|item| self.to(item)).collect(),
            AstKind::ArrowFunctionExpression(it) => it.params.items.iter().map(|item| self.to(item)).collect(),
            _ => Vec::new(),
        }
    }

    /// The variable of a parameter that is one name.
    pub fn bound(self) -> Option<Name<'w>> {
        match self.kind() {
            AstKind::FormalParameter(it) => self.to(it.pattern.get_binding_identifier()?).name(),
            _ => None,
        }
    }

    pub fn is_name(self) -> bool {
        matches!(self.kind(), AstKind::IdentifierReference(_))
    }

    pub fn is_loop(self) -> bool {
        matches!(
            self.kind(),
            AstKind::ForStatement(_)
                | AstKind::ForOfStatement(_)
                | AstKind::ForInStatement(_)
                | AstKind::WhileStatement(_)
                | AstKind::DoWhileStatement(_)
        )
    }
}
