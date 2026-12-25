//! Which projects with JavaScript files the engine leaves to the Node check, because TypeScript 7 reads
//! something in them differently from the JavaScript compiler.
use super::syntax::{
    T, accessed_name, expression, is_access, is_class_like, is_named, is_plain_assignment, is_string_literal_like,
    own_text, unwrap,
};
use super::{At, Cx, Found, documented, documented_functions, documented_names, script_fields};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;
use std::collections::{BTreeSet, HashSet};

/// `NodeBuilderFlags.NoTruncation` of the compiler: write the whole type.
const NO_TRUNCATION: u32 = 1;

/// `require('./cart')`, `module.exports` or `exports.total = ...`.
fn is_commonjs(t: T, node: u32) -> bool {
    match t.kind(node) {
        K::CALL_EXPRESSION => {
            expression(t, node).is_some_and(|callee| is_named(t, callee, "require"))
                && t.listed(node, "arguments")
                    .first()
                    .is_some_and(|name| is_string_literal_like(t.kind(*name)))
        }
        kind if is_access(kind) => {
            let is_of = |name: &str| expression(t, node).is_some_and(|object| is_named(t, object, name));
            (is_of("module") && accessed_name(t, node).as_deref() == Some("exports"))
                || (is_of("exports") && is_plain_assignment(t, node))
        }
        _ => false,
    }
}

fn declares_types_or_fields(t: T, node: u32) -> bool {
    t.kind(node) == K::JS_DOC_TYPE_EXPRESSION || script_fields::field_of_class(t, node).is_some()
}

/// The names of the types a file declares.
fn type_names(t: T) -> Vec<String> {
    let is_type = |node: &u32| {
        is_class_like(t.kind(*node))
            || matches!(
                t.kind(*node),
                K::INTERFACE_DECLARATION
                    | K::TYPE_ALIAS_DECLARATION
                    | K::ENUM_DECLARATION
                    | K::JS_DOC_TYPEDEF_TAG
                    | K::JS_DOC_CALLBACK_TAG
            )
    };
    (ROOT..t.count())
        .filter(is_type)
        .filter_map(|node| t.child(node, "name"))
        .map(|name| own_text(t, name))
        .collect()
}

/// Whether what the function returns holds neither a function nor a type of the project, so that nothing in
/// the facts can come from it.
fn returns_plain_data(cx: &mut Cx, project_types: &HashSet<String>, function: At) -> Found<bool> {
    let Some(kind) = cx.type_at(function)? else {
        return Ok(false);
    };
    let text = cx.type_text(&kind, Some(NO_TRUNCATION))?;
    let mut words = text.split(|part: char| !(part.is_alphanumeric() || part == '_' || part == '$'));
    Ok(text.matches("=>").count() == 1 && !words.any(|word| project_types.contains(word)))
}

/// `let cart = null`, `let cart;` or `const carts = []`. Where implicit `any` is allowed, the JavaScript
/// compiler takes the type from later assignments and TypeScript 7 takes `any`.
fn is_untyped_variable(t: T, node: u32) -> bool {
    let is_statement = || {
        t.parent(node)
            .and_then(|list| t.parent(list))
            .is_some_and(|holder| matches!(t.kind(holder), K::VARIABLE_STATEMENT | K::FOR_STATEMENT))
    };
    if t.kind(node) != K::VARIABLE_DECLARATION || !is_statement() || t.documented_child(node, "type").is_some() {
        return false;
    }
    let Some(value) = t.child(node, "initializer").map(|value| unwrap(t, value)) else {
        return true;
    };
    match t.kind(value) {
        K::NULL_KEYWORD | K::VOID_EXPRESSION => true,
        K::ARRAY_LITERAL_EXPRESSION => t.listed(value, "elements").is_empty(),
        _ => is_named(t, value, "undefined"),
    }
}

/// The first script whose documented types the compilers read differently.
fn differing_comments(cx: &mut Cx, files: &[u32], scripts: &[u32], implicit_any: bool) -> Found<Option<u32>> {
    if let Some(file) = scripts
        .iter()
        .find(|file| !documented::reads_documented_types_alike(&cx.table(**file), implicit_any))
    {
        return Ok(Some(*file));
    }
    let mut project_types = None;
    for file in scripts {
        let table = cx.table(*file);
        let functions: BTreeSet<u32> = (ROOT..table.count())
            .filter_map(|node| documented::function_in_options(&table, node))
            .collect();
        for function in functions {
            let types = project_types
                .get_or_insert_with(|| files.iter().flat_map(|file| type_names(&cx.table(*file))).collect());
            if !returns_plain_data(
                cx,
                types,
                At {
                    file: *file,
                    node: function,
                },
            )? {
                return Ok(Some(*file));
            }
        }
        if documented_functions::differ(cx, &table, *file)? || documented_names::differ(cx, &table, *file)? {
            return Ok(Some(*file));
        }
    }
    Ok(None)
}

/// Why the Node check has to judge the project, naming the first file that causes it. The two compilers resolve
/// CommonJS names differently, so its files stay on the engine only when no script needs what the engine reads
/// from comments and assignments.
pub fn difference(cx: &mut Cx, files: &[u32], implicit_any: bool) -> Found<Option<String>> {
    let scripts: Vec<u32> = files
        .iter()
        .copied()
        .filter(|file| documented::is_script(cx.path(*file)))
        .collect();
    let find = |cx: &Cx, matches: &dyn Fn(T, u32) -> bool| {
        scripts
            .iter()
            .copied()
            .find(|file| (ROOT..cx.table(*file).count()).any(|node| matches(&cx.table(*file), node)))
    };
    if let Some(file) = differing_comments(cx, files, &scripts, implicit_any)? {
        return Ok(Some(format!(
            "{} declares types in documentation comments that the two compilers read differently",
            cx.path(file)
        )));
    }
    if let Some(file) = find(cx, &is_untyped_variable).filter(|_| implicit_any) {
        return Ok(Some(format!(
            "{} has a variable without a type where implicit `any` is allowed",
            cx.path(file)
        )));
    }
    if let Some(file) = find(cx, &declares_types_or_fields).and_then(|_| find(cx, &is_commonjs)) {
        return Ok(Some(format!(
            "{} is a CommonJS module in a project that declares types or fields the JavaScript way",
            cx.path(file)
        )));
    }
    for file in &scripts {
        if script_fields::differ(cx, &cx.table(*file), *file)? {
            return Ok(Some(format!(
                "{} gives a class members that the two compilers read differently",
                cx.path(*file)
            )));
        }
    }
    Ok(None)
}
