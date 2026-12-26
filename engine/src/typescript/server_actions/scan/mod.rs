//! What one module declares at its top level, and what each declaration calls, checks and writes.
mod filters;
mod given;
mod sql;
mod writes;

use super::names::{hints_at_check, is_check, is_secret};
use crate::typescript::ParsedFile;
use crate::typescript::context::module::{self, Export};
use given::Given;
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Expression, IdentifierReference, Statement};
use oxc_semantic::{NodeId, Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::sync::Arc;
pub use writes::Write;

/// A top-level name that a declaration mentions, and the members read from it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Mention {
    pub name: String,
    pub member: Option<String>,
    /// Called itself, or through the member.
    pub is_called: bool,
}

#[derive(Default, Debug)]
pub struct Piece {
    pub place: (usize, usize),
    /// The call that asks who is signed in.
    pub check: Option<String>,
    /// Something that may be such a check, or that tells callers apart in another way.
    pub hint: bool,
    /// Handles a secret that the caller has to know, or runs in development only.
    pub is_keyed: bool,
    /// Uses a key that lets the client pass the database's own rules.
    pub privileged: bool,
    pub writes: Vec<Write>,
    pub mentions: Vec<Mention>,
    pub is_function: bool,
}

pub struct Imported {
    pub source: String,
    /// `None` stands for the whole module.
    pub name: Option<String>,
}

pub struct Scanned {
    pub has_actions: bool,
    pub exports: Vec<Export>,
    pub imports: HashMap<String, Imported>,
    pub pieces: HashMap<String, Arc<Piece>>,
}

pub struct Code<'b> {
    pub parsed: &'b ParsedFile<'b>,
    pub semantic: Semantic<'b>,
}

impl<'b> Code<'b> {
    pub fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(identifier.reference_id.get()?)
            .symbol_id()
    }

    pub fn is_top_level(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_scope_id(symbol) == self.semantic.scoping().root_scope_id()
    }

    /// What a plain variable is set to where it is declared.
    pub fn initializer(&self, identifier: &IdentifierReference) -> Option<&'b Expression<'b>> {
        let declared = self.semantic.scoping().symbol_declaration(self.symbol(identifier)?);
        match self.semantic.nodes().kind(declared) {
            AstKind::VariableDeclarator(declarator) if declarator.id.get_binding_identifier().is_some() => {
                declarator.init.as_ref()
            }
            _ => None,
        }
    }

    pub fn above(&self, id: NodeId) -> AstKind<'b> {
        let nodes = self.semantic.nodes();
        let mut found = nodes.parent_node(id);
        while matches!(
            found.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::ChainExpression(_)
                | AstKind::AwaitExpression(_)
        ) {
            found = nodes.parent_node(found.id());
        }
        found.kind()
    }
}

/// The last name of what is called: `getUser` in `client.auth.getUser()`.
pub fn called<'e>(callee: &'e Expression) -> Option<&'e str> {
    match callee.get_inner_expression() {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

type Declared = (Vec<String>, Span, u32, bool);

fn is_function(value: Option<&Expression>) -> bool {
    matches!(
        value.map(Expression::get_inner_expression),
        Some(
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) | Expression::CallExpression(_)
        )
    )
}

fn declared(statement: &Statement) -> Vec<Declared> {
    let declaration = match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        Statement::ExportDefaultDeclaration(export) => {
            let (id, function) = match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => (function.id.as_ref(), true),
                ExportDefaultDeclarationKind::ClassDeclaration(class) => (class.id.as_ref(), false),
                other => (None, is_function(other.as_expression())),
            };
            let names = std::iter::once("default".to_string())
                .chain(id.map(|id| id.name.to_string()))
                .collect();
            return vec![(
                names,
                export.span,
                id.map_or(export.span.start, |id| id.span.start),
                function,
            )];
        }
        other => other.as_declaration(),
    };
    match declaration {
        Some(Declaration::FunctionDeclaration(function)) => {
            let id = function.id.as_ref().map(|id| (id.name.to_string(), id.span.start));
            id.map(|(name, start)| (vec![name], function.span, start, true))
                .into_iter()
                .collect()
        }
        Some(Declaration::ClassDeclaration(class)) => {
            let id = class.id.as_ref().map(|id| (id.name.to_string(), id.span.start));
            id.map(|(name, start)| (vec![name], class.span, start, false))
                .into_iter()
                .collect()
        }
        Some(Declaration::VariableDeclaration(variables)) => {
            let each = variables.declarations.iter().map(|each| {
                let names = each
                    .id
                    .get_binding_identifiers()
                    .iter()
                    .map(|id| id.name.to_string())
                    .collect();
                (names, each.span, each.span.start, is_function(each.init.as_ref()))
            });
            each.collect()
        }
        _ => Vec::new(),
    }
}

fn imports(parsed: &ParsedFile) -> HashMap<String, Imported> {
    use oxc_ast::ast::ImportDeclarationSpecifier as Specifier;
    let mut found = HashMap::new();
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let Some(source) = import.source.value.as_str().filter(|_| !import.import_kind.is_type()) else {
            continue;
        };
        for specifier in import.specifiers.iter().flatten() {
            let name = match specifier {
                Specifier::ImportSpecifier(named) if named.import_kind.is_type() => continue,
                Specifier::ImportSpecifier(named) => Some(named.imported.name().to_string()),
                Specifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                Specifier::ImportNamespaceSpecifier(_) => None,
            };
            let imported = Imported {
                source: source.to_string(),
                name,
            };
            found.insert(specifier.local().name.to_string(), imported);
        }
    }
    found
}

fn mention(code: &Code, id: NodeId, identifier: &IdentifierReference) -> Option<Mention> {
    let symbol = code.symbol(identifier).filter(|symbol| code.is_top_level(*symbol))?;
    let nodes = code.semantic.nodes();
    let parent = nodes.parent_kind(id);
    if matches!(
        parent,
        AstKind::TSTypeReference(_) | AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_)
    ) {
        return None;
    }
    let (mut member, mut outer) = (None, identifier.span);
    if let AstKind::StaticMemberExpression(found) = code.above(id) {
        member = Some(found.property.name.to_string());
        outer = found.span;
    }
    let mut around = nodes.ancestors(id).map(oxc_semantic::AstNode::kind);
    let above = around.find(|above| above.span() != outer && above.span().contains_inclusive(outer));
    let is_called =
        matches!(above, Some(AstKind::CallExpression(call)) if call.callee.span().contains_inclusive(outer));
    Some(Mention {
        name: code.semantic.scoping().symbol_name(symbol).to_string(),
        member,
        is_called,
    })
}

fn piece(code: &Code, nodes: &[(NodeId, AstKind)], start: u32, is_function: bool) -> Piece {
    let lines = &code.parsed.lines;
    let place = (
        lines.line(start) as usize,
        lines.column_utf16(code.parsed.text, start) as usize + 1,
    );
    let mut piece = Piece {
        place,
        is_function,
        ..Piece::default()
    };
    let given = Given::of(code, nodes);
    for (id, kind) in nodes {
        match kind {
            AstKind::CallExpression(call) => {
                if let Some(name) = called(&call.callee) {
                    if piece.check.is_none() && is_check(name, call.arguments.is_empty()) {
                        piece.check = Some(name.to_string());
                    }
                    piece.hint |= hints_at_check(name);
                    piece.is_keyed |= is_secret(name);
                }
                piece.writes.extend(writes::of_call(code, &given, *id, call));
            }
            AstKind::TaggedTemplateExpression(tagged) => {
                piece.writes.extend(sql::of_template(&given, tagged));
            }
            AstKind::IdentifierReference(identifier) => {
                if let Some(mention) = mention(code, *id, identifier).filter(|one| !piece.mentions.contains(one)) {
                    piece.mentions.push(mention);
                }
            }
            AstKind::BindingIdentifier(name) => piece.is_keyed |= is_secret(&name.name),
            AstKind::IdentifierName(name) => {
                piece.is_keyed |= name.name == "NODE_ENV" || is_secret(&name.name);
                piece.privileged |= is_service_key(&name.name);
            }
            AstKind::StringLiteral(text) => {
                let text = text.value.as_str().unwrap_or_default();
                piece.is_keyed |= !text.contains(' ') && is_secret(text);
                piece.privileged |= is_service_key(text);
            }
            _ => {}
        }
    }
    piece
}

fn is_service_key(name: &str) -> bool {
    let name = name.to_ascii_lowercase().replace('_', "");
    name.contains("servicerole") || name.contains("supabasesecret")
}

pub fn module(parsed: &ParsedFile, relative: &str) -> Scanned {
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(parsed.program)
        .semantic;
    let code = Code { parsed, semantic };
    let mut ordered: Vec<(NodeId, AstKind)> = code
        .semantic
        .nodes()
        .iter()
        .map(|node| (node.id(), node.kind()))
        .collect();
    ordered.sort_by_key(|(_, kind)| kind.span().start);
    let mut pieces = HashMap::new();
    for (names, span, start, is_function) in parsed.program.body.iter().flat_map(declared) {
        let from = ordered.partition_point(|(_, kind)| kind.span().start < span.start);
        let to = ordered.partition_point(|(_, kind)| kind.span().start < span.end);
        let piece = Arc::new(piece(&code, &ordered[from..to], start, is_function));
        pieces.extend(names.into_iter().map(|name| (name, piece.clone())));
    }
    let has_actions = parsed
        .program
        .directives
        .iter()
        .any(|directive| directive.directive == "use server");
    Scanned {
        has_actions,
        exports: module::of(parsed, relative).exports,
        imports: imports(parsed),
        pieces,
    }
}
