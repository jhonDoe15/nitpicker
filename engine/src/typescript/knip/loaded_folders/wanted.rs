//! The words that a file has to contain to call one of the functions that load what they are given.
use super::exported::{common_export, name_at};
use super::loads::Helpers;
use super::paths::module::{DEFAULT, Module, WHOLE, key_name, required};
use super::read_module;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportSpecifier, Expression, ImportDeclarationSpecifier, ObjectPropertyKind, Statement,
};
use std::collections::BTreeSet;
use std::path::Path;

pub type Words = BTreeSet<String>;

/// How many modules may give a function a new name before it is called.
const MAX_ROUNDS: usize = 8;

pub fn is_in(words: &Words, text: &str) -> bool {
    words.iter().any(|word| text.contains(word.as_str()))
}

/// What an import calls the module: its name without the ending, or that of its folder.
fn called(file: &Path) -> Option<String> {
    let stem = file.file_stem()?.to_string_lossy().into_owned();
    let stem = stem.split('.').next().unwrap_or_default().to_string();
    if stem != "index" {
        return Some(stem);
    }
    file.parent()?
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// The names of the functions, and those that other modules export them under. `each` reads the files whose text a
/// condition accepts.
pub fn words(helpers: &Helpers, each: impl Fn(&(dyn Fn(&str) -> bool + Sync), &Words) -> Words) -> Words {
    let own = helpers.keys().flat_map(|(file, start)| {
        let names = read_module(file, |module| name_at(module, *start)).unwrap_or_default();
        names.into_iter().chain(called(file))
    });
    let mut words: Words = own.collect();
    for _ in 0..MAX_ROUNDS {
        let is_renaming = |text: &str| {
            (text.contains("export") && text.contains(" as ")
                || text.contains("export default")
                || text.contains("export const")
                || text.contains("exports"))
                && is_in(&words, text)
        };
        let known = words.len();
        let found = each(&is_renaming, &words);
        words.extend(found);
        if words.len() == known {
            break;
        }
    }
    words
}

/// Whether a value is one of the functions, or an object that has it.
fn stands_for(value: &Expression, names: &Words) -> bool {
    match value.get_inner_expression() {
        Expression::Identifier(name) => names.contains(name.name.as_str()),
        Expression::NewExpression(new) => stands_for(&new.callee, names),
        Expression::StaticMemberExpression(member) => {
            names.contains(member.property.name.as_str()) || stands_for(&member.object, names)
        }
        Expression::ObjectExpression(fields) => fields.properties.iter().any(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => stands_for(&property.value, names),
            ObjectPropertyKind::SpreadProperty(spread) => stands_for(&spread.argument, names),
        }),
        other => required(other).is_some_and(|source| is_source(&source, names)),
    }
}

fn is_source(source: &str, names: &Words) -> bool {
    called(Path::new(source)).is_some_and(|module| names.contains(&module))
}

/// The names of the module that stand for one of the functions, also under the name of an import.
fn locals(module: &Module, words: &Words) -> Words {
    let mut names = words.clone();
    for statement in &module.parsed.program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                let is_module = is_source(import.source.value.as_str().unwrap_or_default(), words);
                for specifier in import.specifiers.iter().flatten() {
                    let is_wanted = match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(named) => {
                            words.contains(named.imported.name().as_str())
                                || is_module && named.imported.name() == DEFAULT
                        }
                        _ => is_module,
                    };
                    if is_wanted {
                        names.insert(specifier.local().name.to_string());
                    }
                }
            }
            Statement::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    if let (BindingPattern::BindingIdentifier(id), Some(value)) = (&declarator.id, &declarator.init)
                        && stands_for(value, &names)
                    {
                        names.insert(id.name.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    names
}

/// The names that `export { .. }` and `export { .. } from` give the functions.
fn respelled(specifiers: &[ExportSpecifier], names: &Words, is_module: bool) -> Vec<String> {
    let is_wanted = |each: &&ExportSpecifier| {
        names.contains(each.local.name().as_str()) || is_module && each.local.name() == DEFAULT
    };
    specifiers
        .iter()
        .filter(is_wanted)
        .map(|each| each.exported.name().to_string())
        .collect()
}

fn declared(declaration: &Declaration, names: &Words) -> Vec<String> {
    let Declaration::VariableDeclaration(variables) = declaration else {
        return Vec::new();
    };
    let is_wanted = |init: &Option<Expression>| init.as_ref().is_some_and(|value| stands_for(value, names));
    let named = variables
        .declarations
        .iter()
        .filter(|declarator| is_wanted(&declarator.init));
    named
        .filter_map(|declarator| Some(declarator.id.get_binding_identifier()?.name.to_string()))
        .collect()
}

/// The names of `exports.name = value` and `module.exports = { name: value }`; `default` for the whole value.
fn assigned(statement: &Statement, names: &Words) -> Vec<String> {
    let Some((name, value)) = common_export(statement).filter(|(_, value)| stands_for(value, names)) else {
        return Vec::new();
    };
    let own = if name == WHOLE { DEFAULT } else { name };
    let fields = match value.get_inner_expression() {
        Expression::ObjectExpression(fields) => fields.properties.as_slice(),
        _ => &[],
    };
    let keys = fields.iter().filter_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) if stands_for(&property.value, names) => key_name(&property.key),
        _ => None,
    });
    std::iter::once(own.to_string()).chain(keys).collect()
}

/// The names under which the module exports one of the functions, and its own when that is its default export.
pub fn exported(module: &Module, words: &Words) -> Words {
    let names = locals(module, words);
    let of_statement = |statement: &Statement| match statement {
        Statement::ExportNamedDeclaration(export) => respelled(&export.specifiers, &names, false),
        Statement::ExportFromDeclaration(export) => {
            let source = export.source.value.as_str().unwrap_or_default();
            respelled(&export.specifiers, &names, is_source(source, words))
        }
        Statement::ExportDeclaration(export) => declared(&export.declaration, &names),
        Statement::ExportDefaultDeclaration(export) => {
            let value = export
                .declaration
                .as_expression()
                .filter(|value| stands_for(value, &names));
            value.map(|_| DEFAULT.to_string()).into_iter().collect()
        }
        other => assigned(other, &names),
    };
    let mut found: Words = module.parsed.program.body.iter().flat_map(of_statement).collect();
    if found.remove(DEFAULT) {
        found.extend(called(&module.file));
    }
    found
}
