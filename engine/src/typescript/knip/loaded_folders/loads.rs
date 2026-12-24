//! The paths that a module hands to `import()` or `require()`, and those it hands to a function that loads them.
use super::exported::{Place, function_from};
use super::paths::module::{Module, WHOLE};
use super::paths::shape::property;
use super::paths::text::{Tail, Text};
use super::paths::value::{Reader, Texts};
use crate::typescript::knip::files::paths;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_semantic::NodeId;
use std::collections::HashMap;
use std::path::Path;

const LOADING_CALLBACKS: [&str; 3] = ["map", "forEach", "flatMap"];

/// What the functions of the project load, by function: paths that start with a parameter.
pub type Helpers = HashMap<Place, Vec<Text>>;

/// A text that may leave no fixed name between a bracket and the next, so a load worth reading for.
pub fn has_open_load(text: &str) -> bool {
    let is_open = |rest: &str| {
        let Some(argument) = rest.trim_start().strip_prefix('(') else { return false };
        let argument = argument.trim_start();
        let Some(quote) = argument.chars().next().filter(|first| matches!(first, '"' | '\'')) else { return true };
        let after = argument[1..].split_once(quote).map(|(_, after)| after.trim_start());
        !after.is_some_and(|after| after.starts_with([')', ',']))
    };
    let named = |word: &'static str| text.match_indices(word).any(|(at, _)| is_open(&text[at + word.len()..]));
    text.contains("(require)") || text.contains("createRequire") || named("import") || named("require")
}

fn is_require(module: &Module, expression: &Expression) -> bool {
    let Expression::Identifier(name) = expression.get_inner_expression() else { return false };
    if module.symbol(name).is_none() {
        return name.name == "require";
    }
    module.initializer(name).is_some_and(|init| match init.get_inner_expression() {
        Expression::CallExpression(call) => {
            matches!(&call.callee, Expression::Identifier(callee) if callee.name == "createRequire")
        }
        _ => false,
    })
}

fn required<'b>(module: &Module<'b>, call: &'b CallExpression<'b>) -> Option<&'b Expression<'b>> {
    let first = call.arguments.first().and_then(Argument::as_expression)?;
    if is_require(module, &call.callee) {
        return Some(first);
    }
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else { return None };
    let hands_on = LOADING_CALLBACKS.contains(&member.property.name.as_str()) && is_require(module, first);
    hands_on.then_some(&member.object)
}

/// The paths the module loads that a run completes, relative ones made absolute.
pub fn loads(module: &Module, root: &Path) -> Texts {
    let reader = Reader { module, root };
    let nodes = module.semantic.nodes().iter();
    let loaded = nodes.filter_map(|node| match node.kind() {
        AstKind::ImportExpression(import) => Some(&import.source),
        AstKind::CallExpression(call) => required(module, call),
        _ => None,
    });
    loaded
        .flat_map(|path| reader.texts(path))
        .filter(|text| text.tail != Tail::None)
        .map(|text| if text.fixed.starts_with('.') && text.start.is_none() { beside(&module.file, text) } else { text })
        .collect()
}

fn beside(file: &Path, text: Text) -> Text {
    Text::fixed(file.to_string_lossy()).folder(true).then(text)
}

fn called(module: &Module, id: NodeId, call: &CallExpression) -> Option<Place> {
    let from = |source: &str, name: &str| function_from(source, name, &module.file);
    let here = |start: u32| (module.file.clone(), start);
    match call.callee.get_inner_expression() {
        Expression::Identifier(callee) => match module.imported(callee) {
            Some((source, name)) => from(&source, &name),
            None => module.function_of(module.symbol(callee)?).map(|function| here(function.start())),
        },
        Expression::StaticMemberExpression(member) => match member.object.get_inner_expression() {
            Expression::ThisExpression(_) => {
                module.own_method(id, member.property.name.as_str()).map(|function| here(function.start()))
            }
            Expression::Identifier(owner) => {
                let (source, name) = module.imported(owner)?;
                (name == WHOLE).then(|| from(&source, member.property.name.as_str())).flatten()
            }
            _ => None,
        },
        _ => None,
    }
}

fn argument<'b>(call: &'b CallExpression<'b>, index: usize, key: Option<&str>) -> Option<&'b Expression<'b>> {
    let given = call.arguments.get(index)?.as_expression()?;
    match (key, given.get_inner_expression()) {
        (None, _) => Some(given),
        (Some(key), Expression::ObjectExpression(fields)) => property(fields, key),
        _ => None,
    }
}

/// A path given to a function: a relative one is read from the working folder or beside the function's module.
fn placed(text: Text, helper: &Path, root: &Path) -> Texts {
    if text.is_absolute() {
        return vec![text];
    }
    let from_root = Text::process_folder(root).joined(text.clone(), false);
    let is_beside = text.fixed.starts_with('.');
    std::iter::once(from_root).chain(is_beside.then(|| beside(helper, text))).collect()
}

/// The paths that the calls of the module make the `helpers` load.
pub fn handed_on(module: &Module, root: &Path, helpers: &Helpers) -> Texts {
    let reader = Reader { module, root };
    let mut found = Vec::new();
    for node in module.semantic.nodes().iter() {
        let AstKind::CallExpression(call) = node.kind() else { continue };
        let Some(place) = called(module, node.id(), call).filter(|place| helpers.contains_key(place)) else { continue };
        for load in &helpers[&place] {
            let Some(slot) = &load.start else { continue };
            let Some(given) = argument(call, slot.index, slot.key.as_deref()) else { continue };
            let known = |text: &&Text| text.start.is_some() || !text.fixed.is_empty();
            for text in reader.texts(given).iter().filter(known) {
                found.extend(placed(load.with(text), &place.0, root));
            }
        }
    }
    found
}

/// The files whose path a load may complete: relative to the project, with `/`.
pub fn completed<'n>(names: &'n [String], root: &Path, start: &str, tail: Tail) -> Vec<&'n String> {
    let whole = root.to_string_lossy();
    let Some(prefix) = start.strip_prefix(whole.as_ref()).and_then(|rest| rest.strip_prefix('/')).map(String::from)
    else {
        return Vec::new();
    };
    let is_direct = |rest: &str| match rest.split_once('/') {
        None => true,
        Some((_, inner)) => inner.starts_with("index.") && !inner.contains('/'),
    };
    let fits =
        |name: &&String| name.strip_prefix(prefix.as_str()).is_some_and(|rest| tail == Tail::Deep || is_direct(rest));
    names.iter().filter(fits).collect()
}

/// The absolute start of a path through a `paths` alias of the project's tsconfig.
pub fn through_alias(text: Text, aliases: &[(String, Vec<String>)]) -> Texts {
    if text.is_absolute() || text.fixed.is_empty() {
        return vec![text];
    }
    let found = aliases.iter().find_map(|(key, targets)| {
        let rest = text.fixed.strip_prefix(key.split_once('*')?.0)?;
        Some(targets.iter().map(|target| paths::normalize(&target.replacen('*', rest, 1))).collect::<Vec<_>>())
    });
    let moved = |fixed: String| Text { fixed, ..text.clone() };
    found.map_or_else(|| vec![text.clone()], |starts| starts.into_iter().map(moved).collect())
}
