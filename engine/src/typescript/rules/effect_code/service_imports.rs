//! `effect-no-service-constructor-imports`: a value import of `makeX` from a relative module whose text also builds
//! a Layer and names `X`, outside test files.
use super::effect_program;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const RULE: &str = "effect-no-service-constructor-imports";
const EXTENSIONS: [&str; 8] = ["", ".ts", ".tsx", ".mts", ".cts", ".js", ".mjs", ".jsx"];
const INDEX_FILES: [&str; 4] = ["index.ts", "index.tsx", "index.mts", "index.js"];
const SOURCE_FOR_COMPILED: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];
static CONSTRUCTOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^make([A-Z][A-Za-z0-9_]*)$").expect("pattern"));
static TEST_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:test|spec)\.[cm]?[jt]sx?$").expect("pattern"));
static COMPILED_EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:[cm]?js|jsx)$").expect("pattern"));
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z_$][A-Za-z0-9_$]*").expect("pattern"));

fn message(name: &str, capability: &str, source: &str) -> String {
    format!(
        "`{name}` builds the `{capability}` service that `{source}` also provides as a Layer; calling it directly skips the dependency wiring. Provide the Layer and `yield* {capability}` where it is used. Tests may call the constructor."
    )
}

/// `path.resolve(path.dirname(importer), specifier)`, made lexically normal as Node does.
fn resolved(importer: &str, specifier: &str) -> String {
    let directory = Path::new(importer).parent().map(Path::to_path_buf).unwrap_or_default();
    let joined = std::path::absolute(directory.join(specifier)).unwrap_or_else(|_| directory.join(specifier));
    let mut normal = PathBuf::new();
    for part in joined.components() {
        match part {
            std::path::Component::ParentDir => {
                normal.pop();
            }
            std::path::Component::CurDir => {}
            other => normal.push(other),
        }
    }
    normal.to_string_lossy().into_owned()
}

fn candidates(importer: &str, specifier: &str) -> Vec<String> {
    let base = resolved(importer, specifier);
    let stem = COMPILED_EXTENSION.replace(&base, "").into_owned();
    EXTENSIONS
        .iter()
        .map(|extension| format!("{base}{extension}"))
        .chain(SOURCE_FOR_COMPILED.iter().map(|extension| format!("{stem}{extension}")))
        .chain(
            INDEX_FILES
                .iter()
                .map(|file| Path::new(&base).join(file).to_string_lossy().into_owned()),
        )
        .collect()
}

/// `path.extname`: the extension of the last part, none for a name that only starts with a dot.
fn has_extension(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.trim_start_matches('.').contains('.')
}

fn module_text(importer: &str, specifier: &str) -> Option<String> {
    let found = candidates(importer, specifier)
        .into_iter()
        .find(|file| has_extension(file) && Path::new(file).is_file())?;
    std::fs::read(found)
        .ok()
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
}

fn provides_layer_for(text: &str, capability: &str) -> bool {
    text.contains("Layer.") && IDENTIFIER.find_iter(text).any(|name| name.as_str() == capability)
}

/// The imported name and the capability of a value specifier named like `makeX`.
fn constructor_import(specifier: Node) -> Option<(String, String)> {
    let is_value = specifier.is("ImportSpecifier") && specifier.text("importKind").as_deref() != Some("type");
    let name = specifier
        .node("imported")
        .filter(|imported| is_value && imported.is("Identifier"))?
        .name()?
        .into_owned();
    let capability = CONSTRUCTOR.captures(&name)?.get(1)?.as_str().to_string();
    Some((name, capability))
}

pub fn check(context: &mut Context) {
    if TEST_FILE.is_match(context.file.path) {
        return;
    }
    let Some(program) = effect_program(context, RULE) else {
        return;
    };
    let importer = context.file.path;
    let mut found = Vec::new();
    for declaration in program.subtree().filter(|node| node.is("ImportDeclaration")) {
        let Some(source) = declaration.node("source").and_then(|source| source.text("value")) else {
            continue;
        };
        if !source.starts_with('.') || declaration.text("importKind").as_deref() == Some("type") {
            continue;
        }
        let text = module_text(importer, &source);
        for specifier in declaration.nodes("specifiers") {
            let Some((name, capability)) = constructor_import(specifier) else {
                continue;
            };
            if text
                .as_deref()
                .is_some_and(|text| provides_layer_for(text, &capability))
            {
                found.push((specifier.start(), specifier.end(), message(&name, &capability, &source)));
            }
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
