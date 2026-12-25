//! `no-ui-framework-in-domain`: domain/ imports no UI framework or UI state library, directly or through shared/, and
//! renders no JSX. The plugin passes the framework pattern (`frameworks`) and, for each module source of the file,
//! the framework it reaches through shared/ modules (`through-shared`): that walk resolves modules as the compiler
//! does.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::literal_text;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashMap;

const RULE: &str = "no-ui-framework-in-domain";
const EXCEPTION: &str = "An exception fits only when a framework requires this file in domain/.";
const SOURCE_HOLDERS: [&str; 4] = [
    "ImportDeclaration",
    "ImportExpression",
    "ExportNamedDeclaration",
    "ExportAllDeclaration",
];

/// `moduleSourceOf`: the module a statement or `require(...)` call names.
fn module_source_of(node: Node) -> Option<String> {
    if SOURCE_HOLDERS.contains(&node.kind()) {
        return literal_text(node.node("source"));
    }
    if node.is("TSImportEqualsDeclaration") {
        let reference = node
            .node("moduleReference")
            .filter(|reference| reference.is("TSExternalModuleReference"))?;
        return literal_text(reference.node("expression"));
    }
    let required = node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"));
    if required {
        literal_text(node.list("arguments").first().copied().flatten())
    } else {
        None
    }
}

fn ui_framework(source: &str) -> String {
    format!(
        "domain/ does not import a UI framework or UI state library (`{source}`): components, hooks and stores live in adapters/ (or shared/ui) and call the logic in domain/, which takes and returns plain values. {EXCEPTION}"
    )
}

fn through_shared(framework: &str, source: &str) -> String {
    format!(
        "domain/ does not import a UI framework or UI state library, here `{framework}` through `{source}`: components, hooks and stores live in adapters/ (or shared/ui) and call the logic in domain/, which takes and returns plain values. {EXCEPTION}"
    )
}

fn jsx_in_domain() -> String {
    format!(
        "domain/ does not render: JSX belongs to a component in adapters/ (or shared/ui), which calls the logic in domain/ and renders its plain result. {EXCEPTION}"
    )
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let Some(frameworks) = context
        .setting(&format!("{RULE}.frameworks"))
        .and_then(|pattern| Regex::new(pattern).ok())
    else {
        return;
    };
    let reached: HashMap<String, String> = context
        .setting(&format!("{RULE}.through-shared"))
        .and_then(|map| serde_json::from_str(map).ok())
        .unwrap_or_default();
    let mut found = Vec::new();
    for node in view.nodes() {
        if node.is("JSXElement") || node.is("JSXFragment") {
            if node.parent().is_some_and(|parent| !parent.kind().starts_with("JSX")) {
                found.push((node.start(), node.end(), jsx_in_domain()));
            }
            continue;
        }
        let Some(source) = module_source_of(node) else { continue };
        if frameworks.is_match(&source) {
            found.push((node.start(), node.end(), ui_framework(&source)));
        } else if let Some(framework) = reached.get(&source) {
            found.push((node.start(), node.end(), through_shared(framework, &source)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
