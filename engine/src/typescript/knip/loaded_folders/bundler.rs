//! The folders that a bundler loads at build time: `import.meta.glob` of Vite and `require.context` of webpack.
use super::loads::is_require;
use super::paths::module::Module;
use super::paths::pattern::data_ending;
use super::paths::text::Text;
use super::paths::value::{Reader, Texts};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use std::path::Path;

const GLOBS: [&str; 2] = ["glob", "globEager"];

pub fn is_named_in(text: &str) -> bool {
    text.contains("import.meta.glob") || text.contains("require.context")
}

/// The files that the call loads; nothing when it is no call for a bundler.
pub fn loaded<'b>(reader: &Reader<'_, 'b>, module: &Module, root: &Path, call: &'b CallExpression<'b>) -> Texts {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return Texts::new();
    };
    let Some(first) = call.arguments.first().and_then(Argument::as_expression) else {
        return Texts::new();
    };
    let name = member.property.name.as_str();
    match member.object.get_inner_expression() {
        Expression::ImportMeta(_) if GLOBS.contains(&name) => {
            let patterns = reader
                .texts(first)
                .into_iter()
                .filter(|pattern| !pattern.fixed.starts_with('!'));
            let whole = |pattern: Text| {
                if pattern.fixed.starts_with('/') {
                    Text::fixed(root.to_string_lossy()).then(pattern)
                } else {
                    pattern
                }
            };
            patterns.map(whole).flat_map(Text::matches).collect()
        }
        owner if name == "context" && is_require(module, owner) => {
            let argument = |at: usize| call.arguments.get(at).and_then(Argument::as_expression);
            let is_flat = argument(1).is_some_and(
                |deep| matches!(deep.get_inner_expression(), Expression::BooleanLiteral(deep) if !deep.value),
            );
            let names = Text {
                end: argument(2).and_then(data_ending).unwrap_or_default(),
                ..if is_flat { Text::unknown() } else { Text::unknown_path() }
            };
            reader
                .texts(first)
                .into_iter()
                .map(|folder| folder.joined(names.clone(), false))
                .collect()
        }
        _ => Texts::new(),
    }
}
