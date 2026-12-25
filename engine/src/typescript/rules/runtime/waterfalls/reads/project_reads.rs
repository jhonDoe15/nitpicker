//! `project-reads/read-only-functions.mts`: whether a call is of a function that only reads, a function of this file
//! or one imported from a project file, followed through at most four re-exports.
use super::exported_functions::{Found, exported_function};
use super::read_calls::{Env, is_read_call};
use super::read_only_bodies::is_read_only_body;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, View};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

const MAX_CHARACTERS: usize = 500_000;
const MAX_HOPS: usize = 4;

static VERDICTS: LazyLock<Mutex<HashMap<(String, String, String, String), bool>>> = LazyLock::new(Default::default);

fn is_source(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some(dot) = name.rfind('.') else { return false };
    matches!(
        &name[dot + 1..],
        "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "jsx" | "tsx"
    )
}

enum Hop {
    Verdict(bool),
    Forward {
        file: String,
        specifier: String,
        name: String,
    },
    Nothing,
}

fn hop(file: &str, specifier: &str, name: &str, orms: &[String]) -> Hop {
    let Some(path) = Modules::shared().project_file(specifier, Path::new(file)) else {
        return Hop::Nothing;
    };
    let path_text = path.to_string_lossy().into_owned();
    if !is_source(&path_text) {
        return Hop::Nothing;
    }
    let Some(text) = std::fs::read(&path)
        .ok()
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
    else {
        return Hop::Nothing;
    };
    if text.encode_utf16().count() > MAX_CHARACTERS {
        return Hop::Nothing;
    }
    let found = with_side_parsed(&path_text, &text, |parsed| {
        let view = View::of(parsed.program, parsed.halves);
        match exported_function(view.program(), name) {
            Some(Found::Function(function)) => {
                Hop::Verdict(is_read_only_body(function, &|call| is_read_call(call, orms)))
            }
            Some(Found::Forwarded { specifier, name }) => Hop::Forward {
                file: path_text.clone(),
                specifier,
                name,
            },
            None => Hop::Nothing,
        }
    });
    found.unwrap_or_else(|| {
        note_unread(&path);
        Hop::Nothing
    })
}

fn imported_is_read_only(file: &str, specifier: &str, name: &str, orms: &[String]) -> bool {
    let key = (
        file.to_string(),
        specifier.to_string(),
        name.to_string(),
        orms.join("\0"),
    );
    if let Some(known) = VERDICTS.lock().expect("lock").get(&key) {
        return *known;
    }
    let mut pending = vec![(file.to_string(), specifier.to_string(), name.to_string())];
    let mut at = 0;
    let mut verdict = false;
    while let Some((from, specifier, name)) = pending.get(at).cloned() {
        at += 1;
        match hop(&from, &specifier, &name, orms) {
            Hop::Verdict(found) => {
                verdict = found;
                break;
            }
            Hop::Forward { file, specifier, name } if pending.len() < MAX_HOPS => pending.push((file, specifier, name)),
            _ => {}
        }
    }
    VERDICTS.lock().expect("lock").insert(key, verdict);
    verdict
}

fn imported_name(node: Node) -> Option<String> {
    match node.kind() {
        "ImportDefaultSpecifier" => Some("default".to_string()),
        "ImportSpecifier" => node
            .node("imported")
            .filter(|imported| imported.is("Identifier"))
            .and_then(|imported| imported.name())
            .map(Cow::into_owned),
        _ => None,
    }
}

/// `callsReadOnlyFunction`: the call is of a plain name that stands for one function, and that function only reads.
pub fn calls_read_only_function<'v>(call: Node<'v>, env: &Env<'_, '_, 'v>) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("Identifier")) else {
        return false;
    };
    let definitions = defs(env.scopes, callee);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let local = match definition.kind {
        DefKind::FunctionName => Some(definition.node),
        DefKind::Variable => {
            let constant = definition
                .node
                .parent()
                .and_then(|declaration| declaration.text("kind"))
                .as_deref()
                == Some("const");
            definition
                .node
                .node("init")
                .filter(|init| constant && is_function_node(*init))
        }
        DefKind::ImportBinding => {
            let source = definition.node.parent().filter(|source| {
                source.is("ImportDeclaration") && source.text("importKind").as_deref() != Some("type")
            });
            let found = imported_name(definition.node).zip(
                source
                    .and_then(|source| source.node("source"))
                    .and_then(crate::typescript::rules::react::string_of),
            );
            return found.is_some_and(|(name, specifier)| imported_is_read_only(env.path, &specifier, &name, env.orms));
        }
        _ => None,
    };
    local
        .filter(|function| is_function_node(*function))
        .is_some_and(|function| is_read_only_body(function, &|inner| is_read_call(inner, env.orms)))
}
