//! `fixed-values/fixed-expression.mts`: whether a schema reads only parts that never change.
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const FIXED_GLOBALS: [&str; 18] = [
    "undefined",
    "NaN",
    "Infinity",
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "Symbol",
    "Date",
    "RegExp",
    "Array",
    "Object",
    "Map",
    "Set",
    "Error",
    "File",
    "Blob",
    "URL",
];
const CHANGING: [&str; 9] = [
    "ThisExpression",
    "Super",
    "AwaitExpression",
    "YieldExpression",
    "NewExpression",
    "AssignmentExpression",
    "UpdateExpression",
    "TaggedTemplateExpression",
    "ImportExpression",
];
const TYPE_WRAPPERS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];

struct Scan<'s, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    root: Node<'v>,
    zod: &'s HashSet<String>,
    seen: HashSet<u32>,
}

fn is_name(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("MemberExpression") {
        return parent.node("property") == Some(node) && !parent.flag("computed");
    }
    parent.is("Property")
        && parent.node("key") == Some(node)
        && parent.node("value") != Some(node)
        && !parent.flag("computed")
}

fn chain_start(node: Node) -> Node {
    let next = match node.kind() {
        "CallExpression" => node.node("callee"),
        "MemberExpression" => node.node("object"),
        _ => None,
    };
    next.map_or(node, chain_start)
}

fn is_const(declarator: Node) -> bool {
    declarator
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const")
}

fn is_schema_root(scan: &mut Scan, callee: Node) -> bool {
    let start = chain_start(callee);
    if !start.is("Identifier") {
        return false;
    }
    if start.name().is_some_and(|name| scan.zod.contains(name.as_ref())) {
        return true;
    }
    let Some(definition) = scan
        .scopes
        .declared_named(start)
        .and_then(|symbol| scan.scopes.defs(symbol).into_iter().next())
    else {
        return false;
    };
    if definition.kind != DefKind::Variable || !is_const(definition.node) {
        return false;
    }
    let Some(init) = definition.node.node("init") else {
        return false;
    };
    scan.seen.insert(init.index) && is_schema_root(scan, init)
}

fn is_fixed_name(scan: &Scan, node: Node) -> bool {
    let symbol = scan.scopes.declared_named(node);
    let found = symbol.and_then(|symbol| Some((symbol, scan.scopes.defs(symbol).into_iter().next()?)));
    let Some((symbol, definition)) = found else {
        return node.name().is_some_and(|name| FIXED_GLOBALS.contains(&name.as_ref()));
    };
    if scan.root.start() <= definition.name.start() && definition.name.end() <= scan.root.end()
        || definition.kind == DefKind::ImportBinding
    {
        return true;
    }
    if !scan
        .scopes
        .scope_of(symbol)
        .is_some_and(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global))
    {
        return false;
    }
    match definition.kind {
        DefKind::Variable => is_const(definition.node),
        DefKind::FunctionName | DefKind::ClassName => true,
        _ => definition.node.is("TSEnumDeclaration"),
    }
}

fn visit(scan: &mut Scan, node: Node, deferred: bool) -> bool {
    if node.is("Identifier") {
        return is_name(node) || is_fixed_name(scan, node);
    }
    if node.kind().starts_with("TS") && !TYPE_WRAPPERS.contains(&node.kind()) {
        return true;
    }
    if !deferred && CHANGING.contains(&node.kind()) {
        return false;
    }
    if !deferred && node.is("CallExpression") && !node.node("callee").is_some_and(|callee| is_schema_root(scan, callee))
    {
        return false;
    }
    if node.is("ThisExpression") {
        return false;
    }
    let later = deferred || matches!(node.kind(), "ArrowFunctionExpression" | "FunctionExpression");
    node.children().into_iter().all(|child| visit(scan, child, later))
}

pub fn is_fixed_schema<'v>(scopes: &Scopes<'_, 'v>, root: Node<'v>, zod: &HashSet<String>) -> bool {
    let mut scan = Scan {
        scopes,
        root,
        zod,
        seen: HashSet::new(),
    };
    visit(&mut scan, root, false)
}
