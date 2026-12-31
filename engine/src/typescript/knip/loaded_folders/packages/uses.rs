//! The specifiers that a module hands to what loads or finds a package.
use super::super::loads::{CREATE_REQUIRE, is_require};
use super::super::paths::module::{Module, literal};
use super::super::paths::text::Text;
use super::super::paths::value::{Reader, Texts};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, TemplateLiteral};
use std::path::Path;

const REQUIRE: &str = "require";
const FIND_MANIFEST: &str = "findPackageJSON";
const INSTALLED: &str = "node_modules";
const LOADING_CALLBACKS: [&str; 3] = ["map", "forEach", "flatMap"];

pub fn may_load(text: &str) -> bool {
    [
        "import(",
        "import (",
        "import.meta.resolve",
        CREATE_REQUIRE,
        FIND_MANIFEST,
        INSTALLED,
    ]
    .iter()
    .any(|word| text.contains(word))
        || names_require(text)
}

/// Whether the text has `require` as a whole name, not as a part of `required`.
fn names_require(text: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
    let bytes = text.as_bytes();
    text.match_indices(REQUIRE).any(|(at, _)| {
        let before = at.checked_sub(1).map(|before| bytes[before]);
        let after = bytes.get(at + REQUIRE.len()).copied();
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}

fn first<'b>(call: &'b CallExpression<'b>) -> Option<&'b Expression<'b>> {
    call.arguments.first().and_then(Argument::as_expression)
}

/// Whether the function finds or loads the package that its first argument names.
fn is_loader(module: &Module, callee: &Expression) -> bool {
    if is_require(module, callee) {
        return true;
    }
    match callee.get_inner_expression() {
        Expression::Identifier(name) => name.name == FIND_MANIFEST,
        Expression::StaticMemberExpression(member) => match member.property.name.as_str() {
            FIND_MANIFEST => true,
            "resolve" => {
                matches!(member.object.get_inner_expression(), Expression::ImportMeta(_))
                    || is_require(module, &member.object)
            }
            _ => false,
        },
        _ => false,
    }
}

/// What `path.join(folder, 'node_modules', name, ..)` names below `node_modules`.
fn installed<'b>(reader: &Reader<'_, 'b>, module: &Module, call: &'b CallExpression<'b>) -> Texts {
    let is_path = module
        .library_call(&call.callee)
        .is_some_and(|(_, name)| matches!(name.as_str(), "join" | "resolve"));
    if !is_path {
        return Texts::new();
    }
    let parts: Vec<&'b Expression<'b>> = call.arguments.iter().filter_map(Argument::as_expression).collect();
    let at = parts
        .iter()
        .position(|part| literal(part).is_some_and(|text| below(&text).is_some()));
    let Some(at) = at else { return Texts::new() };
    let start = literal(parts[at])
        .and_then(|text| below(&text).map(str::to_string))
        .unwrap_or_default();
    let rest = parts[at + 1..].iter().take(2).map(|part| reader.texts(part));
    rest.fold(vec![Text::fixed(start)], |found, next| {
        let whole = |one: &Text| {
            next.iter()
                .map(|other| one.clone().joined(other.clone(), false))
                .collect::<Vec<_>>()
        };
        found.iter().flat_map(whole).collect()
    })
}

/// What a path names below its last `node_modules`; nothing when it does not go through one.
fn below(path: &str) -> Option<&str> {
    let (before, after) = path.rsplit_once(INSTALLED)?;
    let is_folder = before.is_empty() || before.ends_with('/');
    let rest = if after.is_empty() {
        Some(after)
    } else {
        after.strip_prefix('/')
    };
    rest.filter(|_| is_folder)
}

/// Whether a template reads like a path: a pattern has a star, and a text for people has spaces.
fn is_path(template: &TemplateLiteral) -> bool {
    template
        .quasis
        .iter()
        .all(|quasi| !quasi.value.raw.as_str().contains(['*', ' ', '\n', '\t']))
}

/// What a template such as `${folder}/node_modules/${name}` names below `node_modules`.
fn within<'b>(reader: &Reader<'_, 'b>, template: &'b TemplateLiteral<'b>) -> Texts {
    let quasis = template.quasis.iter().enumerate();
    let found = quasis.filter_map(|(at, quasi)| {
        let start = below(quasi.value.cooked.as_ref()?.as_str()?)?;
        Some(match template.expressions.get(at) {
            Some(next) => {
                let next = reader.texts(next);
                next.into_iter()
                    .map(|next| Text::fixed(start).then(next))
                    .collect::<Texts>()
            }
            None => vec![Text::fixed(start)],
        })
    });
    found.flatten().collect()
}

/// The specifiers of the module, also those that start with a parameter.
pub fn named(module: &Module, root: &Path) -> Texts {
    let reader = Reader::of(module, root);
    let mut found = Texts::new();
    for node in module.semantic.nodes().iter() {
        match node.kind() {
            AstKind::ImportExpression(import) => found.extend(reader.texts(&import.source)),
            AstKind::TemplateLiteral(template) if is_path(template) => found.extend(within(&reader, template)),
            AstKind::CallExpression(call) => {
                found.extend(installed(&reader, module, call));
                let Some(first) = first(call) else { continue };
                if is_loader(module, &call.callee) {
                    found.extend(reader.texts(first));
                } else if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
                    && LOADING_CALLBACKS.contains(&member.property.name.as_str())
                    && is_loader(module, first)
                {
                    found.extend(reader.texts(&member.object));
                }
            }
            _ => {}
        }
    }
    found
}
