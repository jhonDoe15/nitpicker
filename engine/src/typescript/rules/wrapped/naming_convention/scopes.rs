//! The two scope questions the rule asks of typescript-eslint's scope manager: whether a declaration's scope is the
//! global or module scope, and whether an `export { name }` or `export default name` names it there.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use std::collections::HashSet;

/// Declarations a type-only reference does not see.
const VALUE_ONLY: [DefKind; 4] = [
    DefKind::Variable,
    DefKind::FunctionName,
    DefKind::Parameter,
    DefKind::CatchClause,
];
const FUNCTIONS: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
];
const SCOPES: [&str; 10] = [
    "StaticBlock",
    "SwitchStatement",
    "CatchClause",
    "WithStatement",
    "ClassDeclaration",
    "ClassExpression",
    "TSModuleDeclaration",
    "TSEnumDeclaration",
    "TSConditionalType",
    "TSMappedType",
];

fn lexical(declaration: Option<Node>) -> bool {
    declaration.is_some_and(|declaration| {
        declaration.is("VariableDeclaration") && declaration.text("kind").as_deref() != Some("var")
    })
}

/// Whether the scope manager gives this node a scope of its own.
fn opens_scope(node: Node) -> bool {
    let kind = node.kind();
    match kind {
        "BlockStatement" => !node
            .parent()
            .is_some_and(|parent| FUNCTIONS.contains(&parent.kind()) && parent.node("body") == Some(node)),
        "ForStatement" => lexical(node.node("init")),
        "ForInStatement" | "ForOfStatement" => lexical(node.node("left")),
        "TSInterfaceDeclaration" | "TSTypeAliasDeclaration" => node.node("typeParameters").is_some(),
        "TSFunctionType"
        | "TSConstructorType"
        | "TSCallSignatureDeclaration"
        | "TSConstructSignatureDeclaration"
        | "TSMethodSignature" => true,
        _ => FUNCTIONS.contains(&kind) || SCOPES.contains(&kind),
    }
}

/// The block of the scope `getScope` finds from `start`, the node itself included: the first node on the way up
/// that opens one, or the program.
pub fn scope_block(start: Option<Node>) -> Option<u32> {
    let start = start?;
    std::iter::once(start)
        .chain(start.ancestors())
        .find(|node| node.is("Program") || opens_scope(*node))
        .map(|node| node.index)
}

pub fn is_program_scope(start: Option<Node>) -> bool {
    scope_block(start).is_some_and(|index| start.is_some_and(|node| node.view.at(index).is("Program")))
}

/// The names that `export { name }` or `export default name` reference, each with the block of the scope that
/// declares the variable it reads.
pub fn exported_names(view: &View, scopes: &Scopes) -> HashSet<(String, u32)> {
    let mut names = HashSet::new();
    for node in view.nodes().filter(|node| node.is("Identifier")) {
        let Some(parent) = node.parent() else { continue };
        let exporting = match parent.kind() {
            "ExportSpecifier" => {
                parent.node("local") == Some(node)
                    && parent
                        .parent()
                        .is_some_and(|declaration| declaration.node("source").is_none())
            }
            "ExportDefaultDeclaration" => parent.node("declaration") == Some(node),
            _ => false,
        };
        let type_only = [Some(parent), parent.parent()]
            .into_iter()
            .flatten()
            .any(|exporter| exporter.text("exportKind").as_deref() == Some("type"));
        let Some(symbol) = scopes.declared_named(node).filter(|_| exporting) else {
            continue;
        };
        if type_only
            && !scopes
                .defs(symbol)
                .iter()
                .any(|definition| !VALUE_ONLY.contains(&definition.kind))
        {
            continue;
        }
        if let Some((_, block)) = scopes.scope_of(symbol) {
            names.insert((scopes.name(symbol).to_string(), block.index));
        }
    }
    names
}

/// `isExported(node, name, scope)`, given the block of `scope`.
pub fn is_exported(node: Node, name: &str, block: Option<u32>, exported: &HashSet<(String, u32)>) -> bool {
    let named = node
        .parent()
        .is_some_and(|parent| parent.is("ExportDefaultDeclaration") || parent.is("ExportNamedDeclaration"));
    named || block.is_some_and(|block| exported.contains(&(name.to_string(), block)))
}
