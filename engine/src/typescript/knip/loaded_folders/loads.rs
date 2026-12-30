//! The paths that a module hands to `import()` or `require()`, and those it hands to a function that loads them.
use super::bundler;
use super::exported::{Exports, Origin, Place, origin_of};
use super::paths::module::{Module, literal};
use super::paths::text::{Tail, Text};
use super::paths::value::{Reader, Texts};
use crate::typescript::EXTENSIONS;
use crate::typescript::knip::files::paths;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_semantic::NodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

const CONSTRUCTOR: &str = "constructor";
pub const CREATE_REQUIRE: &str = "createRequire";
const LOADING_CALLBACKS: [&str; 3] = ["map", "forEach", "flatMap"];

/// What the functions of the project load, by function: paths that start with a parameter.
pub type Helpers = FxHashMap<Place, Vec<Text>>;

/// A text that may leave no fixed name between a bracket and the next, so a load worth reading for.
pub fn has_open_load(text: &str) -> bool {
    let is_open = |rest: &str| {
        let Some(argument) = rest.trim_start().strip_prefix('(') else {
            return false;
        };
        let argument = argument.trim_start();
        let Some(quote) = argument.chars().next().filter(|first| matches!(first, '"' | '\'')) else {
            return true;
        };
        let after = argument[1..].split_once(quote).map(|(_, after)| after.trim_start());
        !after.is_some_and(|after| after.starts_with([')', ',']))
    };
    let named = |word: &'static str| {
        text.match_indices(word)
            .any(|(at, _)| is_open(&text[at + word.len()..]))
    };
    bundler::is_named_in(text)
        || text.contains("(require)")
        || text.contains("createRequire")
        || named("import")
        || named("require")
}

pub fn is_require(module: &Module, expression: &Expression) -> bool {
    let name = match expression.get_inner_expression() {
        Expression::Identifier(name) => name,
        other => return makes_require(other),
    };
    if module.symbol(name).is_none_or(|symbol| module.is_ambient(symbol)) {
        return name.name == "require";
    }
    module.initializer(name).is_some_and(makes_require)
}

/// `createRequire(..)`, also as a member of `node:module`.
fn makes_require(expression: &Expression) -> bool {
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return false;
    };
    match call.callee.get_inner_expression() {
        Expression::Identifier(callee) => callee.name == CREATE_REQUIRE,
        Expression::StaticMemberExpression(member) => member.property.name == CREATE_REQUIRE,
        _ => false,
    }
}

fn required<'b>(module: &Module<'b>, call: &'b CallExpression<'b>) -> Option<&'b Expression<'b>> {
    let first = call.arguments.first().and_then(Argument::as_expression)?;
    if is_require(module, &call.callee) {
        return Some(first);
    }
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let hands_on = LOADING_CALLBACKS.contains(&member.property.name.as_str()) && is_require(module, first);
    hands_on.then_some(&member.object)
}

/// The paths the module loads that its code makes, relative ones made absolute. One that is written out is an import.
pub fn loads(module: &Module, root: &Path) -> Texts {
    let reader = Reader::of(module, root);
    let mut found = Texts::new();
    for node in module.semantic.nodes().iter() {
        let path = match node.kind() {
            AstKind::ImportExpression(import) => Some(&import.source),
            AstKind::CallExpression(call) => {
                found.extend(bundler::loaded(&reader, module, root, call));
                required(module, call)
            }
            _ => None,
        };
        found.extend(
            path.filter(|path| literal(path).is_none())
                .into_iter()
                .flat_map(|path| reader.texts(path)),
        );
    }
    let whole = |text: Text| {
        if text.fixed.starts_with('.') && text.start.is_none() {
            beside(&module.file, text)
        } else {
            text
        }
    };
    found.into_iter().map(whole).collect()
}

fn beside(file: &Path, text: Text) -> Text {
    Text::fixed(file.to_string_lossy()).folder(true).then(text)
}

/// What a call or a `new` runs, with what it is given.
fn called<'b>(module: &Module<'b>, id: NodeId, kind: AstKind<'b>) -> Option<(Origin, &'b [Argument<'b>])> {
    match kind {
        AstKind::CallExpression(call) => {
            let function = match call.callee.get_inner_expression() {
                Expression::Super(_) => {
                    let above = &module.class_around(id)?.heritage.as_ref()?.expression;
                    origin_of(module, above, Some(CONSTRUCTOR))
                }
                callee => origin_of(module, callee, None),
            };
            Some((function?, &call.arguments))
        }
        AstKind::NewExpression(new) => Some((origin_of(module, &new.callee, Some(CONSTRUCTOR))?, &new.arguments)),
        _ => None,
    }
}

/// A path given to a function: a relative one is read from the working folder or beside the function's module.
pub fn placed(text: Text, helper: &Path, root: &Path) -> Texts {
    if text.is_absolute() {
        return vec![text];
    }
    let from_root = Text::process_folder(root).joined(text.clone(), false);
    let is_beside = text.fixed.starts_with('.');
    std::iter::once(from_root)
        .chain(is_beside.then(|| beside(helper, text)))
        .collect()
}

/// What the calls of the module run.
pub fn all_called(module: &Module) -> FxHashSet<Origin> {
    let nodes = module.semantic.nodes().iter();
    nodes
        .filter_map(|node| Some(called(module, node.id(), node.kind())?.0))
        .collect()
}

/// What the calls of the module make the `helpers` load, as it is written, with the module of the helper.
pub fn handed_on(module: &Module, root: &Path, helpers: &Helpers, exports: &Exports) -> Vec<(PathBuf, Text)> {
    let reader = Reader::of(module, root);
    let mut found = Vec::new();
    for node in module.semantic.nodes().iter() {
        let Some((origin, arguments)) = called(module, node.id(), node.kind()) else {
            continue;
        };
        let Some(place) = exports.place(&module.file, &origin) else {
            continue;
        };
        for load in helpers.get(&place).into_iter().flatten() {
            let Some(slot) = &load.start else { continue };
            let Some(given) = arguments.get(slot.index).and_then(Argument::as_expression) else {
                continue;
            };
            let known = |text: &&Text| text.start.is_some() || !text.fixed.is_empty();
            for text in reader.given(given, slot.key.as_deref()).iter().filter(known) {
                found.push((place.0.clone(), load.with(text)));
            }
        }
    }
    found
}

/// The file that a module path without a pattern stands for: as it is written, with an ending, or the index of a
/// folder. A `.js` that is not there stands for the source it is built from.
pub fn named<'n>(names: &'n [String], root: &Path, path: &str) -> Vec<&'n String> {
    let whole = root.to_string_lossy();
    let Some(path) = path
        .strip_prefix(whole.as_ref())
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return Vec::new();
    };
    let path = path.trim_end_matches('/');
    let is_index = |rest: &str| rest.strip_prefix("index.").is_some_and(|end| EXTENSIONS.contains(&end));
    let ends = |name: &&String| match name.strip_prefix(path) {
        Some(rest) if path.is_empty() => is_index(rest),
        Some("") => true,
        Some(rest) => match rest.strip_prefix('/') {
            Some(rest) => is_index(rest),
            None => rest.strip_prefix('.').is_some_and(|end| EXTENSIONS.contains(&end)),
        },
        None => false,
    };
    let found: Vec<&String> = names.iter().filter(ends).collect();
    let source = path
        .rsplit_once('.')
        .map(|(stem, end)| (stem, end.strip_prefix(['m', 'c']).unwrap_or(end)));
    match source {
        Some((stem, "js" | "jsx")) if found.is_empty() => {
            let is_source = |name: &&String| {
                let end = name.strip_prefix(stem).and_then(|rest| rest.strip_prefix('.'));
                matches!(end, Some("ts" | "tsx" | "mts" | "cts"))
            };
            names.iter().filter(is_source).collect()
        }
        _ => found,
    }
}

/// The files whose path a load may complete: relative to the project, with `/`.
pub fn completed<'n>(names: &'n [String], root: &Path, start: &str, tail: Tail) -> Vec<&'n String> {
    if tail == Tail::None {
        return named(names, root, start);
    }
    let whole = root.to_string_lossy();
    let Some(prefix) = start
        .strip_prefix(whole.as_ref())
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return Vec::new();
    };
    let is_direct = |rest: &str| match rest.split_once('/') {
        None => true,
        Some((_, inner)) => inner.starts_with("index.") && !inner.contains('/'),
    };
    let fits = |name: &&String| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| tail == Tail::Deep || is_direct(rest))
    };
    names.iter().filter(fits).collect()
}

/// The absolute start of a path through a `paths` alias of the project's tsconfig.
pub fn through_alias(text: Text, aliases: &[(String, Vec<String>)]) -> Texts {
    if text.is_absolute() || text.fixed.is_empty() {
        return vec![text];
    }
    let found = aliases.iter().find_map(|(key, targets)| {
        let rest = text.fixed.strip_prefix(key.split_once('*')?.0)?;
        Some(
            targets
                .iter()
                .map(|target| paths::normalize(&target.replacen('*', rest, 1)))
                .collect::<Vec<_>>(),
        )
    });
    let moved = |fixed: String| Text { fixed, ..text.clone() };
    found.map_or_else(|| vec![text.clone()], |starts| starts.into_iter().map(moved).collect())
}
