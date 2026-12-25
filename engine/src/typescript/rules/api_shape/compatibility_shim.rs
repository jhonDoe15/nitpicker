//! `no-compatibility-shim`: a `@deprecated` JSDoc block (unless the `jsdoc` option leaves tags to `no-comments`)
//! and a second exported name for something the module already exports.

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const RULE: &str = "no-compatibility-shim";

static DEPRECATED_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\t\n\x0B\x0C\r\p{Z}\x{FEFF}*]*@deprecated(?-u:\b)").expect("pattern"));

fn declared_names(declaration: Option<Node>) -> Vec<String> {
    let Some(declaration) = declaration else {
        return Vec::new();
    };
    let id_name = || {
        declaration
            .node("id")
            .and_then(|id| id.name())
            .map(|name| name.into_owned())
    };
    match declaration.kind() {
        "FunctionDeclaration" | "ClassDeclaration" | "TSTypeAliasDeclaration" | "TSEnumDeclaration" => {
            id_name().into_iter().collect()
        }
        "VariableDeclaration" => declaration
            .nodes("declarations")
            .into_iter()
            .filter_map(|declarator| declarator.node("id").filter(|id| id.is("Identifier")))
            .filter_map(|id| id.name().map(|name| name.into_owned()))
            .collect(),
        _ => Vec::new(),
    }
}

fn exported_name(specifier: Node) -> String {
    let Some(exported) = specifier.node("exported") else {
        return String::new();
    };
    let text = if exported.is("Identifier") {
        exported.name()
    } else {
        exported.text("value")
    };
    text.map(|name| name.into_owned()).unwrap_or_default()
}

fn local_name(specifier: Node) -> Option<String> {
    specifier
        .node("local")
        .and_then(|local| local.name())
        .map(|name| name.into_owned())
}

fn is_own_name(specifier: Node) -> bool {
    local_name(specifier).is_some_and(|name| name == exported_name(specifier))
}

fn is_plain_list(statement: Node) -> bool {
    statement.node("source").is_none() && statement.node("declaration").is_none()
}

fn exported_names(exports: &[Node]) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in exports {
        if is_plain_list(*statement) {
            names.extend(
                statement
                    .nodes("specifiers")
                    .into_iter()
                    .filter(|specifier| is_own_name(*specifier))
                    .filter_map(local_name),
            );
        } else {
            names.extend(declared_names(statement.node("declaration")));
        }
    }
    names
}

fn alias_of(declaration: Option<Node>) -> Option<(String, Option<String>)> {
    let declaration = declaration?;
    let id_name = declaration
        .node("id")
        .and_then(|id| id.name())
        .map(|name| name.into_owned());
    if declaration.is("TSTypeAliasDeclaration") {
        let annotation = unparenthesized_type(declaration.node("typeAnnotation")?);
        let type_name = annotation.node("typeName").filter(|name| name.is("Identifier"));
        let plain = annotation.is("TSTypeReference")
            && annotation.node("typeArguments").is_none()
            && declaration.node("typeParameters").is_none();
        return type_name
            .filter(|_| plain)
            .map(|name| (id_name.unwrap_or_default(), name.name().map(|name| name.into_owned())));
    }
    if !declaration.is("VariableDeclaration") {
        return None;
    }
    let declarators = declaration.nodes("declarations");
    let [only] = declarators.as_slice() else { return None };
    let id = only.node("id").filter(|id| id.is("Identifier"))?;
    let init = only.node("init").filter(|init| init.is("Identifier"))?;
    Some((id.name()?.into_owned(), init.name().map(|name| name.into_owned())))
}

fn deprecated_blocks(context: &Context) -> Vec<(u32, u32)> {
    let file = context.file;
    let mut found = Vec::new();
    for comment in file.program.comments.iter().filter(|comment| comment.is_block()) {
        let span = comment.content_span();
        let value = file.slice(span.start, span.end);
        let lines = value.split(['\n', '\r', '\u{2028}', '\u{2029}']);
        if value.starts_with('*') && lines.into_iter().any(|line| DEPRECATED_TAG.is_match(line)) {
            found.push((comment.span.start, comment.span.end));
        }
    }
    found
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut reports: Vec<(u32, u32, String)> = Vec::new();
    if context.setting(&format!("{RULE}.jsdoc")) != Some("true") {
        let text = "A `@deprecated` declaration keeps the old API next to its replacement. Delete it and update its callers to the replacement in the same change.";
        reports.extend(
            deprecated_blocks(context)
                .into_iter()
                .map(|(start, end)| (start, end, text.to_string())),
        );
    }
    let exports: Vec<Node> = view
        .program()
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ExportNamedDeclaration"))
        .collect();
    let exported = exported_names(&exports);
    let mut aliases: Vec<(Node, (String, Option<String>))> = exports
        .iter()
        .filter_map(|statement| alias_of(statement.node("declaration")).map(|found| (*statement, found)))
        .collect();
    for statement in exports.iter().filter(|statement| is_plain_list(**statement)) {
        for specifier in statement.nodes("specifiers") {
            let alias = exported_name(specifier);
            if !is_own_name(specifier) && alias != "default" {
                aliases.push((specifier, (alias, local_name(specifier))));
            }
        }
    }
    for (node, (alias, target)) in aliases {
        let Some(target) = target.filter(|target| *target != alias && exported.contains(target)) else {
            continue;
        };
        let text = format!(
            "`{alias}` is a second exported name for `{target}`. Delete `{alias}` and update its callers to import `{target}`."
        );
        reports.push((node.start(), node.end(), text));
    }
    for (start, end, text) in reports {
        context.report_range(RULE, start, Some(end), text);
    }
}
