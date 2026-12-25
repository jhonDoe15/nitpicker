//! `value-paths.mts`: the access path a value is written with, and what the variable at its start was read from.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::text_of;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::strings::is_space;
use crate::typescript::types::tables::kind as k;

const WRAPPERS: [u32; 4] = [
    k::PARENTHESIZED_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::AS_EXPRESSION,
    k::SATISFIES_EXPRESSION,
];
const MAX_SOURCES: usize = 4;

pub fn is_undefined(node: &At) -> bool {
    node.is(k::VOID_EXPRESSION) || node.identifier().as_deref() == Some("undefined")
}

pub fn wrapped(node: &At) -> Option<At> {
    if WRAPPERS.contains(&node.kind()) {
        node.child("expression")
    } else {
        None
    }
}

pub fn unwrapped(node: &At) -> At {
    std::iter::successors(Some(node.clone()), wrapped)
        .last()
        .unwrap_or_else(|| node.clone())
}

fn inner_of(node: &At) -> Option<At> {
    match node.kind() {
        k::PROPERTY_ACCESS_EXPRESSION | k::ELEMENT_ACCESS_EXPRESSION => node.child("expression"),
        k::BINARY_EXPRESSION => node.child("left"),
        _ => wrapped(node),
    }
}

fn path_of(value: &At) -> Vec<At> {
    std::iter::successors(Some(value.clone()), inner_of).collect()
}

pub fn root_of(value: &At) -> At {
    path_of(value).pop().unwrap_or_else(|| value.clone())
}

/// The node's text without spaces, `?` and `!`, so that `user!.id` and `user?.id` read the same.
pub fn plain_text(node: &At) -> String {
    text_of(node)
        .chars()
        .filter(|character| !(is_space(*character) || matches!(character, '?' | '!')))
        .collect()
}

pub fn texts_of(value: &At) -> Vec<String> {
    path_of(value).iter().map(plain_text).collect()
}

/// `symbol.valueDeclaration` of an identifier, or of the variable a shorthand property names.
pub fn declaration_of(types: &mut Types, name: &At) -> Option<At> {
    let shorthand = name
        .parent()
        .filter(|parent| parent.is(k::SHORTHAND_PROPERTY_ASSIGNMENT));
    let symbol = match shorthand {
        Some(parent) => types.shorthand_value_symbol(&parent.handle()),
        None => {
            let found = types.session.symbol_at(&name.handle());
            types.answered(found.map(Some)).flatten()
        }
    };
    let declaration = symbol?.value_declaration.clone()?;
    At::of(types, &declaration)
}

pub fn owner_of(declaration: &At) -> At {
    let mut current = declaration.clone();
    while current.is(k::BINDING_ELEMENT) {
        let Some(outer) = current.parent().and_then(|pattern| pattern.parent()) else {
            break;
        };
        current = outer;
    }
    current
}

/// The text a variable adds to the path of the expression it was read from, and that expression.
fn source_of(types: &mut Types, root: &At) -> Option<(String, At)> {
    let declaration = declaration_of(types, root)?;
    if declaration.is(k::VARIABLE_DECLARATION) {
        return Some((String::new(), declaration.child("initializer")?));
    }
    let pattern = declaration
        .parent()
        .filter(|pattern| declaration.is(k::BINDING_ELEMENT) && pattern.is(k::OBJECT_BINDING_PATTERN))?;
    let outer = pattern.parent().filter(|outer| outer.is(k::VARIABLE_DECLARATION))?;
    let name = declaration
        .child("propertyName")
        .or_else(|| declaration.child("name"))?;
    Some((format!(".{}", plain_text(&name)), outer.child("initializer")?))
}

fn source_path(types: &mut Types, value: &At, depth: usize) -> String {
    let access = path_of(value)
        .into_iter()
        .find(|node| !node.is(k::BINARY_EXPRESSION) && wrapped(node).is_none());
    let text = plain_text(access.as_ref().unwrap_or(value));
    let root = root_of(value);
    let Some(name) = root.identifier().filter(|_| depth < MAX_SOURCES) else {
        return text;
    };
    let Some((added, from)) = source_of(types, &root).filter(|(_, from)| root_of(from).is(k::IDENTIFIER)) else {
        return text;
    };
    let rest: String = text.chars().skip(name.chars().count()).collect();
    source_path(types, &from, depth + 1) + &added + &rest
}

/// `sourceTexts`: the path the value has when its variables are replaced by what they were read from.
pub fn source_texts(types: &mut Types, value: &At) -> Vec<String> {
    let source = source_path(types, value, 0);
    if source == source_path(types, value, MAX_SOURCES) {
        return Vec::new();
    }
    let ends = source.match_indices('.').map(|(end, _)| end).chain([source.len()]);
    ends.map(|end| source[..end].to_string()).collect()
}
