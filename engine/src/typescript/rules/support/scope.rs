//! What the rules ask of ESLint's scope manager, answered from oxc's scopes and references and given back as
//! nodes of the ESTree-shaped view.
use super::follow::{Evaluated, Followed};
use super::view::{Node, Value, View};
use crate::typescript::rules::typed::types::Types;
use oxc_ast::AstKind;
use oxc_semantic::{ReferenceId, ScopeId, Semantic, SymbolId};
use oxc_span::GetSpan;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DefKind {
    Variable,
    Parameter,
    FunctionName,
    ClassName,
    ImportBinding,
    CatchClause,
    Type,
    Other,
}

impl DefKind {
    pub fn is_binding(self) -> bool {
        matches!(self, DefKind::Variable | DefKind::Parameter | DefKind::CatchClause)
    }

    pub fn is_declaration(self) -> bool {
        matches!(self, DefKind::Variable | DefKind::FunctionName)
    }

    pub fn is_variable(self) -> bool {
        matches!(self, DefKind::Variable | DefKind::Parameter)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ScopeKind {
    Global,
    Module,
    Function,
    Class,
    Block,
}

impl ScopeKind {
    pub fn is_top_level(self) -> bool {
        matches!(self, ScopeKind::Module | ScopeKind::Global)
    }

    pub fn is_lasting(self) -> bool {
        matches!(self, ScopeKind::Function | ScopeKind::Module | ScopeKind::Global)
    }
}

pub struct Def<'v> {
    pub kind: DefKind,
    /// `definition.node`: the declarator, function, class, import specifier or catch clause.
    pub node: Node<'v>,
    pub name: Node<'v>,
}

pub struct Reference<'v> {
    pub identifier: Node<'v>,
    pub read: bool,
    pub write: bool,
    /// A use in a type, as in `typeof value`: a read for the ESLint scope manager.
    pub as_type: bool,
}

enum Use {
    Reference(ReferenceId),
    Binding(SymbolId),
}

pub struct Scopes<'a, 's> {
    semantic: &'s Semantic<'a>,
    view: &'s View,
    types: Option<&'s RefCell<Types>>,
    identifiers: HashMap<u32, u32>,
    blocks: HashMap<(u32, u32), u32>,
    uses: HashMap<u32, Use>,
    spans: Vec<(u32, u32, ScopeId)>,
    /// For each of `spans`, the closest span that holds it: scopes nested as the text nests them, which is how
    /// ESLint scopes a function written inside a parameter decorator.
    holders: Vec<usize>,
    /// The identifiers oxc gives no reference that ESLint reads in a type, in view order: the entity of
    /// `import x = name` and the parameter name of a type predicate.
    type_names: Vec<Node<'s>>,
    /// What `static_value` found for the variables it followed, by how deep it was.
    pub(super) evaluated: Followed<(SymbolId, usize), Evaluated>,
    /// What a rule's own evaluation found for the variables it followed.
    pub followed: Followed<SymbolId, Evaluated>,
}

const FUNCTIONS: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
];
const BLOCKS: [&str; 12] = [
    "ClassDeclaration",
    "ClassExpression",
    "BlockStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "CatchClause",
    "SwitchStatement",
    "TSModuleDeclaration",
    "StaticBlock",
    "ClassBody",
    "Program",
];

impl<'a, 's> Scopes<'a, 's> {
    /// The same scopes for rules that ask about types too.
    pub fn with_types(mut self, types: &'s RefCell<Types>) -> Scopes<'a, 's> {
        self.types = Some(types);
        self
    }

    /// The compiler's answers for the file, where a rule may ask for them.
    pub fn types(&self) -> Option<&'s RefCell<Types>> {
        self.types
    }

    /// The answer to a question about types, or the answer for "unknown" where nothing can be asked.
    pub fn ask<T: Default>(&self, question: impl FnOnce(&mut Types) -> T) -> T {
        self.types.map_or_default(|types| question(&mut types.borrow_mut()))
    }

    pub fn of(semantic: &'s Semantic<'a>, view: &'s View) -> Scopes<'a, 's> {
        let mut identifiers = HashMap::new();
        let mut blocks = HashMap::new();
        let mut type_names = Vec::new();
        for node in view.nodes() {
            let kind = node.kind();
            if kind == "TSImportEqualsDeclaration" || kind == "TSTypePredicate" {
                type_names.extend(Self::type_name(node));
            }
            if kind == "Identifier" || kind == "JSXIdentifier" {
                let exported_alias = node
                    .parent()
                    .is_some_and(|parent| parent.is("ExportSpecifier") && parent.node("exported") == Some(node));
                if !(exported_alias && identifiers.contains_key(&node.start())) {
                    identifiers.insert(node.start(), node.index);
                }
            } else if FUNCTIONS.contains(&kind) || BLOCKS.contains(&kind) {
                blocks.insert((node.start(), node.end()), node.index);
            }
        }
        let mut uses = HashMap::new();
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::IdentifierReference(reference) => {
                    uses.insert(reference.span.start, Use::Reference(reference.reference_id()))
                }
                AstKind::BindingIdentifier(binding) => binding
                    .symbol_id
                    .get()
                    .and_then(|symbol| uses.insert(binding.span.start, Use::Binding(symbol))),
                _ => None,
            };
        }
        let scoping = semantic.scoping();
        // Nesting depth of each scope, found once from its parent: counting ancestors inside the sort key costs a walk
        // per comparison, which is quadratic on deeply nested input.
        let mut depths = vec![0usize; scoping.scopes_len()];
        for scope in scoping.scope_descendants_from_root() {
            depths[scope.index()] = scoping
                .scope_parent_id(scope)
                .map_or(0, |parent| depths[parent.index()] + 1);
        }
        let mut spans: Vec<(u32, u32, ScopeId)> = scoping
            .scope_descendants_from_root()
            .map(|scope| {
                let span = semantic.nodes().kind(scoping.get_node_id(scope)).span();
                (span.start, span.end, scope)
            })
            .collect();
        spans.sort_by_key(|(start, end, scope)| (*start, std::cmp::Reverse(*end), depths[scope.index()]));
        let holders = Self::holders(&spans);
        Scopes {
            semantic,
            view,
            types: None,
            identifiers,
            blocks,
            uses,
            spans,
            holders,
            type_names,
            evaluated: Followed::default(),
            followed: Followed::default(),
        }
    }

    fn holders(spans: &[(u32, u32, ScopeId)]) -> Vec<usize> {
        let mut holders = Vec::with_capacity(spans.len());
        let mut open: Vec<usize> = Vec::new();
        for (index, (start, end, _)) in spans.iter().enumerate() {
            while open
                .last()
                .is_some_and(|last| !(spans[*last].0 <= *start && *end <= spans[*last].1))
            {
                open.pop();
            }
            holders.push(open.last().copied().unwrap_or(usize::MAX));
            open.push(index);
        }
        holders
    }

    /// The innermost scope that holds an offset, as `getScope` finds it for a node that starts there.
    pub fn scope_at(&self, offset: u32) -> ScopeId {
        let scoping = self.semantic.scoping();
        let mut at = self
            .spans
            .partition_point(|(start, _, _)| *start <= offset)
            .wrapping_sub(1);
        while let Some(&(start, end, scope)) = self.spans.get(at) {
            if start <= offset && offset < end {
                return scope;
            }
            at = self.holders[at];
        }
        scoping.root_scope_id()
    }

    pub fn variable_named(&self, identifier: Node) -> Option<SymbolId> {
        let scoping = self.semantic.scoping();
        let found = match self.uses.get(&identifier.start()) {
            Some(Use::Reference(reference)) => scoping.get_reference(*reference).symbol_id(),
            Some(Use::Binding(symbol)) => Some(*symbol),
            None => {
                let name = identifier.name()?;
                scoping
                    .scope_ancestors(self.scope_at(identifier.start()))
                    .find_map(|scope| {
                        scoping
                            .get_bindings(scope)
                            .iter()
                            .find(|(bound, _)| bound.as_str() == name.as_ref())
                            .map(|(_, symbol)| *symbol)
                    })
            }
        };
        let referenced = matches!(self.uses.get(&identifier.start()), Some(Use::Reference(_)));
        match found {
            Some(symbol) if self.only_dotted_namespace_head(symbol) && referenced => {
                self.variable_by_name(&identifier.name()?, identifier.start())
            }
            Some(symbol) if self.only_dotted_namespace_head(symbol) => None,
            found => found,
        }
    }

    /// Whether a symbol exists only because oxc binds the first name of `namespace a.b {}`, which typescript-eslint's
    /// scope manager does not: the outer or global `a` stays the one rules see.
    pub fn only_dotted_namespace_head(&self, symbol: SymbolId) -> bool {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let redeclared = scoping.symbol_redeclarations(symbol);
        let declared: Vec<(u32, AstKind)> = if redeclared.is_empty() {
            vec![(
                scoping.symbol_span(symbol).start,
                nodes.kind(scoping.symbol_declaration(symbol)),
            )]
        } else {
            redeclared
                .iter()
                .map(|again| (again.span.start, nodes.kind(again.declaration)))
                .collect()
        };
        declared.into_iter().all(|(start, declaration)| {
            let Some(name) = self.identifier_at(start) else {
                return false;
            };
            matches!(declaration, AstKind::TSNamespaceDeclaration(_))
                && std::iter::once(name)
                    .chain(name.ancestors())
                    .find(|node| node.is("TSModuleDeclaration"))
                    .is_some_and(|module| module.node("id") != Some(name))
        })
    }

    /// The scopes from `getScope(node)` outwards as ESLint scopes catch clauses, with the catch scopes whose body the
    /// node is not in, each with the span of its body, whose declarations the parameter does not see. oxc scopes a
    /// parameter and its body as one scope held by the body, inside an empty scope of the clause, so a walk up from
    /// a node in the parameter (or in a function there) meets the clause's scope without passing the body's.
    fn node_scopes(&self, node: Node) -> (Vec<ScopeId>, Vec<(ScopeId, u32, u32)>) {
        let scoping = self.semantic.scoping();
        let mut chain = Vec::new();
        let mut hidden = Vec::new();
        for scope in scoping.scope_ancestors(self.scope_at(node.start())) {
            if let AstKind::CatchClause(clause) = self.semantic.nodes().kind(scoping.get_node_id(scope)) {
                let span = clause.body.span;
                let body = self.scope_at(span.start);
                if body != scope && chain.last() != Some(&body) {
                    chain.push(body);
                    hidden.push((body, span.start, span.end));
                }
            }
            chain.push(scope);
        }
        (chain, hidden)
    }

    /// The variables of each scope from `getScope(node)` outwards, the root scope left out, as `node_scopes` sees them.
    pub fn visible_variables(&self, node: Node) -> Vec<Vec<SymbolId>> {
        let scoping = self.semantic.scoping();
        let (chain, catch) = self.node_scopes(node);
        let root = scoping.root_scope_id();
        chain
            .into_iter()
            .take_while(|scope| *scope != root)
            .map(|scope| {
                let symbols = scoping
                    .get_bindings(scope)
                    .values()
                    .copied()
                    .filter(|symbol| !self.only_dotted_namespace_head(*symbol));
                symbols
                    .filter(|symbol| !Self::in_body(scoping.symbol_span(*symbol).start, scope, &catch))
                    .collect()
            })
            .collect()
    }

    fn in_body(offset: u32, scope: ScopeId, hidden: &[(ScopeId, u32, u32)]) -> bool {
        hidden
            .iter()
            .any(|(held, start, end)| *held == scope && *start <= offset && offset < *end)
    }

    /// `findVariable(context, node, name)`: the name looked up along the scopes from `getScope(node)`.
    pub fn find_by_name(&self, name: &str, node: Node) -> Option<SymbolId> {
        let scoping = self.semantic.scoping();
        let (chain, catch) = self.node_scopes(node);
        chain.into_iter().find_map(|scope| {
            let symbol = scoping.get_binding(scope, name.into())?;
            (!self.only_dotted_namespace_head(symbol)
                && !Self::in_body(scoping.symbol_span(symbol).start, scope, &catch))
            .then_some(symbol)
        })
    }

    /// The variable an identifier reads or writes, when it is a reference: not a declared name, a property name or a
    /// name no scope binds.
    pub fn referenced(&self, identifier: Node) -> Option<SymbolId> {
        match self.uses.get(&identifier.start()) {
            Some(Use::Reference(reference)) => self.semantic.scoping().get_reference(*reference).symbol_id(),
            _ => None,
        }
    }

    /// Whether oxc made the identifier a reference, resolved or not.
    pub fn is_reference(&self, identifier: Node) -> bool {
        matches!(self.uses.get(&identifier.start()), Some(Use::Reference(_)))
    }

    /// Every variable of the file.
    pub fn symbols(&self) -> impl Iterator<Item = SymbolId> + '_ {
        self.semantic.scoping().symbol_ids()
    }

    /// The variable a name has in the scope at an offset, as `scope.set` looked up along the chain.
    pub fn variable_by_name(&self, name: &str, offset: u32) -> Option<SymbolId> {
        let scoping = self.semantic.scoping();
        scoping.scope_ancestors(self.scope_at(offset)).find_map(|scope| {
            scoping
                .get_bindings(scope)
                .iter()
                .find(|(bound, symbol)| bound.as_str() == name && !self.only_dotted_namespace_head(**symbol))
                .map(|(_, symbol)| *symbol)
        })
    }

    /// The variable a name is declared as, values or types, as `findVariable` finds it by name: oxc resolves a
    /// value use only to a value binding, so a name that only an interface or type alias declares has no
    /// reference symbol, and is found along the scope chain instead.
    pub fn declared_named(&self, identifier: Node) -> Option<SymbolId> {
        self.variable_named(identifier)
            .or_else(|| self.variable_by_name(&identifier.name()?, identifier.start()))
    }

    /// Whether the binding comes from an import, `import type` included.
    pub fn is_import(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_flags(symbol).is_import()
    }

    /// Whether the binding is declared at the top level of the file.
    pub fn is_top_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.semantic.scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    pub fn name(&self, symbol: SymbolId) -> &str {
        self.semantic.scoping().symbol_name(symbol)
    }

    fn identifier_at(&self, start: u32) -> Option<Node<'s>> {
        self.identifiers.get(&start).map(|index| self.view.at(*index))
    }

    /// The text of a node as it is written.
    pub fn source(&self, node: Node) -> &'a str {
        &self.semantic.source_text()[node.start() as usize..node.end() as usize]
    }

    pub fn defs(&self, symbol: SymbolId) -> Vec<Def<'s>> {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let redeclared = scoping.symbol_redeclarations(symbol);
        let declared: Vec<(u32, AstKind)> = if redeclared.is_empty() {
            vec![(
                scoping.symbol_span(symbol).start,
                nodes.kind(scoping.symbol_declaration(symbol)),
            )]
        } else {
            redeclared
                .iter()
                .map(|again| (again.span.start, nodes.kind(again.declaration)))
                .collect()
        };
        declared
            .into_iter()
            .filter_map(|(start, declaration)| {
                let name = self.identifier_at(start)?;
                let (kind, wanted): (DefKind, &[&str]) = match declaration {
                    AstKind::VariableDeclarator(_) => (DefKind::Variable, &["VariableDeclarator"]),
                    AstKind::FormalParameter(_) | AstKind::FormalParameterRest(_) => (DefKind::Parameter, &FUNCTIONS),
                    AstKind::Function(_) => (DefKind::FunctionName, &FUNCTIONS),
                    AstKind::Class(_) => (DefKind::ClassName, &["ClassDeclaration", "ClassExpression"]),
                    AstKind::ImportSpecifier(_)
                    | AstKind::ImportDefaultSpecifier(_)
                    | AstKind::ImportNamespaceSpecifier(_) => (
                        DefKind::ImportBinding,
                        &["ImportSpecifier", "ImportDefaultSpecifier", "ImportNamespaceSpecifier"],
                    ),
                    AstKind::CatchParameter(_) | AstKind::CatchClause(_) => (DefKind::CatchClause, &["CatchClause"]),
                    AstKind::TSTypeAliasDeclaration(_) => (DefKind::Type, &["TSTypeAliasDeclaration"]),
                    AstKind::TSInterfaceDeclaration(_) => (DefKind::Type, &["TSInterfaceDeclaration"]),
                    AstKind::TSTypeParameter(_) => (DefKind::Type, &["TSTypeParameter"]),
                    AstKind::TSEnumDeclaration(_) => (DefKind::Other, &["TSEnumDeclaration"]),
                    AstKind::TSNamespaceDeclaration(_) => (DefKind::Other, &["TSModuleDeclaration"]),
                    AstKind::TSEnumMember(_) => (DefKind::Other, &["TSEnumMember"]),
                    AstKind::TSImportEqualsDeclaration(_) => (DefKind::ImportBinding, &["TSImportEqualsDeclaration"]),
                    _ => return None,
                };
                let node = std::iter::once(name)
                    .chain(name.ancestors())
                    .find(|candidate| wanted.contains(&candidate.kind()))?;
                if node.is("TSModuleDeclaration") && node.node("id") != Some(name) {
                    return None;
                }
                Some(Def { kind, node, name })
            })
            .collect()
    }

    fn initialized(definition: &Def) -> bool {
        if definition.kind != DefKind::Variable {
            return false;
        }
        let looped = definition
            .node
            .parent()
            .and_then(|declaration| declaration.parent().map(|statement| (declaration, statement)));
        definition.node.get("init") != Value::Null
            || looped.is_some_and(|(declaration, statement)| {
                matches!(statement.kind(), "ForInStatement" | "ForOfStatement")
                    && statement.node("left") == Some(declaration)
            })
    }

    /// `variable.references`, the write at an initialized declaration included, in source order.
    pub fn references(&self, symbol: SymbolId) -> Vec<Reference<'s>> {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let mut found: Vec<Reference> = scoping
            .get_resolved_references(symbol)
            .filter_map(|reference| {
                let identifier = self.identifier_at(nodes.kind(reference.node_id()).span().start)?;
                let unwritten = reference.is_write() && !writes_through_wrappers(identifier);
                let (read, write) = (reference.is_read() || unwritten, reference.is_write() && !unwritten);
                Some(Reference {
                    identifier,
                    read,
                    write,
                    as_type: reference.flags().is_type(),
                })
            })
            .collect();
        let written = self.defs(symbol).into_iter().filter(Self::initialized);
        found.extend(written.map(|definition| Reference {
            identifier: definition.name,
            read: false,
            write: true,
            as_type: false,
        }));
        found.sort_by_key(|reference| reference.identifier.start());
        found
    }

    /// `variable.references` as the ESLint scope manager lists them: also the names oxc leaves without a reference,
    /// the entity of `import x = name` and the parameter name of a type predicate, as reads in a type.
    pub fn refers_within(&self, symbols: &[SymbolId], node: Node) -> bool {
        symbols.iter().any(|symbol| {
            self.references(*symbol)
                .iter()
                .any(|reference| node.contains(reference.identifier))
        })
    }

    pub fn references_with_types(&self, symbol: SymbolId) -> Vec<Reference<'s>> {
        let mut found = self.references(symbol);
        for identifier in &self.type_names {
            let resolved = identifier
                .name()
                .and_then(|name| self.variable_by_name(&name, identifier.start()));
            if resolved == Some(symbol) {
                found.push(Reference {
                    identifier: *identifier,
                    read: false,
                    write: false,
                    as_type: true,
                });
            }
        }
        found.sort_by_key(|reference| reference.identifier.start());
        found
    }

    fn type_name(node: Node<'s>) -> Option<Node<'s>> {
        let named = if node.is("TSImportEqualsDeclaration") {
            let mut entity = node.node("moduleReference");
            while let Some(qualified) = entity.filter(|entity| entity.is("TSQualifiedName")) {
                entity = qualified.node("left");
            }
            entity
        } else {
            node.node("parameterName")
        };
        named.filter(|named| named.is("Identifier"))
    }

    fn block_of(&self, scope: ScopeId) -> Option<(ScopeKind, Node<'s>)> {
        let scoping = self.semantic.scoping();
        let declared = self.semantic.nodes().kind(scoping.get_node_id(scope));
        let kind = match declared {
            AstKind::Program(_) if self.semantic.source_type().is_module() => ScopeKind::Module,
            AstKind::Program(_) => ScopeKind::Global,
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => ScopeKind::Function,
            AstKind::Class(_) => ScopeKind::Class,
            _ => ScopeKind::Block,
        };
        let span = declared.span();
        let block = if matches!(declared, AstKind::Program(_)) {
            Some(self.view.program())
        } else {
            self.blocks
                .get(&(span.start, span.end))
                .map(|index| self.view.at(*index))
        };
        // oxc scopes a catch clause with its parameter and its body as one scope held by the body; ESLint's catch
        // scope has the clause as its block.
        let block = block.map(|node| {
            node.parent()
                .filter(|clause| {
                    node.is("BlockStatement") && clause.is("CatchClause") && clause.node("body") == Some(node)
                })
                .unwrap_or(node)
        });
        block.map(|node| (kind, node))
    }

    /// `variable.scope`: its type and its `block`.
    pub fn scope_of(&self, symbol: SymbolId) -> Option<(ScopeKind, Node<'s>)> {
        self.block_of(self.semantic.scoping().symbol_scope_id(symbol))
    }

    /// `scopeManager.acquire(node).variables` for a program or function, in source order.
    pub fn acquired(&self, container: Node) -> Vec<SymbolId> {
        let scoping = self.semantic.scoping();
        if container.is("Program") && self.semantic.source_type().is_module() {
            return Vec::new();
        }
        let scope = scoping
            .scope_descendants_from_root()
            .find(|scope| self.block_of(*scope).is_some_and(|(_, block)| block == container));
        let mut variables: Vec<SymbolId> =
            scope.map_or_default(|scope| scoping.get_bindings(scope).values().copied().collect());
        variables.sort_by_key(|symbol| scoping.symbol_span(*symbol).start);
        variables
    }

    /// References the file leaves to the global scope, by name.
    pub fn through(&self, name: &str) -> Vec<Node<'s>> {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let unresolved = scoping
            .root_unresolved_references()
            .iter()
            .filter(|(found, _)| found.as_str() == name);
        unresolved
            .flat_map(|(_, references)| references.iter())
            .filter_map(|reference| {
                self.identifier_at(nodes.kind(scoping.get_reference(*reference).node_id()).span().start)
            })
            .collect()
    }
}

/// typescript-eslint unwraps one `as`, `<T>` or `!` around a direct `x = v`, `x += v` or `x++` target; behind
/// `satisfies` or two wrappers the name is only read.
fn writes_through_wrappers(identifier: Node) -> bool {
    let mut outer = identifier;
    let (mut wrappers, mut satisfies) = (0, false);
    while let Some(parent) = outer.parent().filter(|parent| parent.node("expression") == Some(outer)) {
        match parent.kind() {
            "TSSatisfiesExpression" => satisfies = true,
            "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" => {}
            _ => break,
        }
        wrappers += 1;
        outer = parent;
    }
    let target = outer.parent().is_some_and(|parent| {
        parent.is("UpdateExpression") || (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
    });
    !(target && (satisfies || wrappers > 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typescript::rules::support::view::View;
    use oxc_semantic::SemanticBuilder;

    /// What `variable_named` and `declared_named` answer for the last identifier written as `name` in `text`.
    fn answers(path: &str, text: &str, name: &str) -> (bool, bool) {
        crate::typescript::with_parsed(path, text, |file| {
            let built = SemanticBuilder::new().with_build_nodes(true).build(file.program);
            let view = View::of(file.program, file.halves);
            let scopes = Scopes::of(&built.semantic, &view);
            let identifier = view
                .nodes()
                .filter(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
                .last()
                .expect("identifier");
            (
                scopes.variable_named(identifier).is_some(),
                scopes.declared_named(identifier).is_some(),
            )
        })
    }

    #[test]
    fn a_value_use_of_a_name_only_a_type_declares_is_still_declared() {
        assert_eq!(
            answers(
                "a.ts",
                "interface Math { tau: number }\ndeclare const xs: number[];\nMath.max(...xs);",
                "Math"
            ),
            (false, true)
        );
        assert_eq!(
            answers(
                "a.ts",
                "export type load = { cached: boolean };\nexport const run = () => load(1);",
                "load"
            ),
            (false, true)
        );
    }

    /// typescript-eslint binds no name of a dotted namespace, so a use of a name its tail repeats is the outer name.
    #[test]
    fn a_use_inside_a_dotted_namespace_sees_past_its_tail_name() {
        assert_eq!(
            answers("a.ts", "import { z } from 'zod';\nnamespace N.z { z.object({}); }", "z"),
            (true, true)
        );
    }

    #[test]
    fn a_name_nothing_declares_is_not_declared() {
        assert_eq!(
            answers("a.ts", "declare const xs: number[];\nMath.max(...xs);", "Math"),
            (false, false)
        );
    }

    #[test]
    fn a_value_declaration_is_found_either_way() {
        assert_eq!(
            answers(
                "a.ts",
                "declare function load(id: string): number;\ninterface load { cached: boolean }\nload('a');",
                "load"
            ),
            (true, true)
        );
    }

    /// typescript-eslint defines no variable for the first name of a dotted namespace, so the outer or global name
    /// stays visible to rules; a plain namespace still declares its name.
    #[test]
    fn the_first_name_of_a_dotted_namespace_is_not_declared() {
        for head in ["namespace", "declare namespace", "module"] {
            assert_eq!(
                answers(
                    "a.ts",
                    &format!("{head} fetch.inner {{ export const a = 1; }}\nfetch('/x');"),
                    "fetch"
                ),
                (false, false),
                "{head}"
            );
        }
        assert_eq!(
            answers(
                "a.ts",
                "function helper(id: any) { return id; }\nnamespace helper.x { }\nhelper(1);",
                "helper"
            ),
            (true, true)
        );
        assert_eq!(answers("a.ts", "namespace fetch { }\nfetch;", "fetch"), (false, true));
    }

    #[test]
    fn a_catch_parameter_is_scoped_by_its_clause() {
        crate::typescript::with_parsed("a.ts", "try {} catch (e) { e; }", |file| {
            let built = SemanticBuilder::new().with_build_nodes(true).build(file.program);
            let view = View::of(file.program, file.halves);
            let scopes = Scopes::of(&built.semantic, &view);
            let parameter = view
                .nodes()
                .find(|node| node.is("Identifier") && node.name().as_deref() == Some("e"))
                .expect("identifier");
            let (kind, block) = scopes
                .scope_of(scopes.variable_named(parameter).expect("variable"))
                .expect("scope");
            assert_eq!((kind, block.kind()), (ScopeKind::Block, "CatchClause"));
        });
    }

    #[test]
    fn a_function_in_a_catch_parameter_default_sees_its_own_scope_first() {
        let text = "try {} catch ({a = (Array) => Array.from(z)}) { let z; }";
        crate::typescript::with_parsed("a.ts", text, |file| {
            let built = SemanticBuilder::new().with_build_nodes(true).build(file.program);
            let view = View::of(file.program, file.halves);
            let scopes = Scopes::of(&built.semantic, &view);
            let used = view
                .nodes()
                .filter(|node| node.is("Identifier") && node.name().as_deref() == Some("Array"))
                .last()
                .expect("identifier");
            let found = scopes.find_by_name("Array", used).expect("parameter");
            assert_eq!(scopes.scope_of(found).map(|(kind, _)| kind), Some(ScopeKind::Function));
            assert!(scopes.find_by_name("a", used).is_some());
            assert!(scopes.find_by_name("z", used).is_none());
            assert_eq!(
                scopes.visible_variables(used).iter().map(Vec::len).collect::<Vec<_>>(),
                vec![1, 1, 0]
            );
        });
    }

    #[test]
    fn top_level_await_before_a_newline_is_one_expression_in_a_module() {
        crate::typescript::with_parsed_module("a.mts", "await\nx;", |file| assert_eq!(file.program.body.len(), 1));
    }

    /// Building the scopes of deeply nested blocks takes time linear in the depth: 200,000 levels cost a fraction of a
    /// second, where a walk per scope took ten seconds or more.
    #[test]
    fn deeply_nested_blocks_are_scoped_in_linear_time() {
        let depth = 200_000;
        let text = format!("{}{}", "{".repeat(depth), "}".repeat(depth));
        let spent = std::thread::Builder::new()
            .stack_size(crate::engine::guard::STACK)
            .spawn(move || {
                crate::typescript::with_parsed("a.ts", &text, |file| {
                    let built = SemanticBuilder::new().with_build_nodes(true).build(file.program);
                    let view = View::of(file.program, file.halves);
                    let started = std::time::Instant::now();
                    Scopes::of(&built.semantic, &view);
                    started.elapsed()
                })
            })
            .expect("thread")
            .join()
            .expect("scopes");
        assert!(
            spent < std::time::Duration::from_secs(4),
            "scopes of {depth} nested blocks took {spent:?}"
        );
    }
}
