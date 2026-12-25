//! `no-dev-dependency-in-production`: production code that imports, requires or re-exports a package its nearest
//! package.json lists only under devDependencies. The caller reads the manifest and passes the development-only
//! names, or the manifest's path when it is not a JSON object.
use crate::typescript::rules::Context;
use crate::typescript::rules::comments::api_node::token_after;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::string_value;
use std::collections::HashSet;

const RULE: &str = "no-dev-dependency-in-production";
const DECLARATIONS: [&str; 3] = ["ImportDeclaration", "ExportNamedDeclaration", "ExportAllDeclaration"];

pub fn package_name_of(specifier: &str) -> Option<String> {
    if specifier.starts_with(['.', '/', '#']) || specifier.starts_with("node:") {
        return None;
    }
    let parts: Vec<&str> = specifier.split('/').collect();
    Some(if specifier.starts_with('@') {
        parts[..parts.len().min(2)].join("/")
    } else {
        parts[0].to_string()
    })
}

fn is_type_only(node: Node) -> bool {
    if !node.is("ImportDeclaration") {
        return node.text("exportKind").as_deref() == Some("type");
    }
    let specifiers = node.nodes("specifiers");
    node.text("importKind").as_deref() == Some("type")
        || (!specifiers.is_empty()
            && specifiers.iter().all(|specifier| {
                specifier.is("ImportSpecifier") && specifier.text("importKind").as_deref() == Some("type")
            }))
}

fn specifier(node: Node) -> Option<Option<String>> {
    if DECLARATIONS.contains(&node.kind()) {
        return (!is_type_only(node)).then(|| string_value(node.node("source")));
    }
    if node.is("ImportExpression") {
        return Some(string_value(node.node("source")));
    }
    let required = node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"));
    required.then(|| string_value(node.list("arguments").first().copied().flatten()))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if let Some(manifest) = context.setting(&format!("{RULE}.unreadable")) {
        let message = format!(
            "{manifest} is not a JSON object, so imports cannot be checked against its dependencies. Fix the file."
        );
        let text = context.file.text;
        let after_hashbang = context
            .file
            .program
            .hashbang
            .as_ref()
            .map_or(0, |hashbang| hashbang.span.end);
        let start = token_after(text, &context.file.program.comments, after_hashbang).unwrap_or(text.len() as u32);
        context.report_range(RULE, start, Some(text.len() as u32), message);
        return;
    }
    let Some(names) = context.setting(&format!("{RULE}.dev-only")) else {
        return;
    };
    let development: HashSet<String> = serde_json::from_str(names).unwrap_or_default();
    let hint = context.setting(&format!("{RULE}.hint")).unwrap_or("").to_string();
    let mut found = Vec::new();
    for node in view.nodes() {
        let Some(Some(specifier)) = specifier(node) else {
            continue;
        };
        if let Some(name) = package_name_of(&specifier).filter(|name| development.contains(name)) {
            found.push((node.start(), node.end(), name));
        }
    }
    for (start, end, name) in found {
        let message = format!(
            "{name} is only a devDependency, but production code imports it. Move it to \"dependencies\" in package.json. {hint}"
        );
        context.report_range(RULE, start, Some(end), message);
    }
}
