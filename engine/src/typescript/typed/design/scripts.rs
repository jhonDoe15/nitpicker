//! Which projects with JavaScript files the engine leaves to the Node check, because TypeScript 7 reads
//! something in them differently from the JavaScript compiler.
use super::syntax::{T, accessed_name, expression, is_access, is_class_like, is_plain_assignment, is_string_literal_like, own_text};
use super::{At, Cx, Found, documented, script_fields};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// `NodeBuilderFlags.NoTruncation` of the compiler: write the whole type.
const NO_TRUNCATION: u32 = 1;

fn is_named(t: T, node: u32, name: &str) -> bool {
    t.kind(node) == K::IDENTIFIER && own_text(t, node) == name
}

/// `require('./cart')`, `module.exports` or `exports.total = ...`.
fn is_commonjs(t: T, node: u32) -> bool {
    match t.kind(node) {
        K::CALL_EXPRESSION => expression(t, node).is_some_and(|callee| is_named(t, callee, "require")) && t.listed(node, "arguments").first().is_some_and(|name| is_string_literal_like(t.kind(*name))),
        kind if is_access(kind) => {
            let is_of = |name: &str| expression(t, node).is_some_and(|object| is_named(t, object, name));
            (is_of("module") && accessed_name(t, node).as_deref() == Some("exports")) || (is_of("exports") && is_plain_assignment(t, node))
        }
        _ => false,
    }
}

fn comments_differ(path: &str) -> String {
    format!("{path} declares types in documentation comments that the two compilers read differently")
}

fn declares_types_or_fields(t: T, node: u32) -> bool {
    t.kind(node) == K::JS_DOC_TYPE_EXPRESSION || script_fields::field_of_class(t, node).is_some()
}

/// The names of the types a file declares.
fn type_names(t: T) -> Vec<String> {
    let is_type = |node: &u32| is_class_like(t.kind(*node)) || matches!(t.kind(*node), K::INTERFACE_DECLARATION | K::TYPE_ALIAS_DECLARATION | K::ENUM_DECLARATION | K::JS_DOC_TYPEDEF_TAG | K::JS_DOC_CALLBACK_TAG);
    (ROOT..t.count()).filter(is_type).filter_map(|node| t.child(node, "name")).map(|name| own_text(t, name)).collect()
}

/// Whether what the function returns holds neither a function nor a type of the project, so that nothing in
/// the facts can come from it.
fn returns_plain_data(cx: &mut Cx, files: &[u32], function: At) -> Found<bool> {
    let Some(kind) = cx.type_at(function)? else { return Ok(false) };
    let text = cx.type_text(&kind, Some(NO_TRUNCATION))?;
    let words: HashSet<&str> = text.split(|part: char| !(part.is_alphanumeric() || part == '_' || part == '$')).collect();
    let names_project_type = files.iter().any(|file| type_names(&cx.table(*file)).iter().any(|name| words.contains(name.as_str())));
    Ok(text.matches("=>").count() == 1 && !names_project_type)
}

/// Why the Node check has to judge the project, naming the first file that causes it. The two compilers resolve
/// CommonJS names differently, so its files stay on the engine only when no script needs what the engine reads
/// from comments and assignments.
pub fn difference(cx: &mut Cx, files: &[u32], implicit_any: bool) -> Found<Option<String>> {
    let scripts: Vec<u32> = files.iter().copied().filter(|file| documented::is_script(cx.path(*file))).collect();
    let find = |cx: &Cx, matches: &dyn Fn(T, u32) -> bool| scripts.iter().copied().find(|file| (ROOT..cx.table(*file).count()).any(|node| matches(&cx.table(*file), node)));
    if let Some(file) = scripts.iter().find(|file| !documented::reads_documented_types_alike(&cx.table(**file), implicit_any)) {
        return Ok(Some(comments_differ(cx.path(*file))));
    }
    for file in &scripts {
        let table = cx.table(*file);
        for function in (ROOT..table.count()).filter_map(|node| documented::function_in_options(&table, node)) {
            if !returns_plain_data(cx, files, At { file: *file, node: function })? {
                return Ok(Some(comments_differ(cx.path(*file))));
            }
        }
    }
    if let Some(file) = find(cx, &declares_types_or_fields).and_then(|_| find(cx, &is_commonjs)) {
        return Ok(Some(format!("{} is a CommonJS module in a project that declares types or fields the JavaScript way", cx.path(file))));
    }
    let file = script_fields::differing_file(cx, files)?;
    Ok(file.map(|file| format!("{} gives a class members that the two compilers read differently", cx.path(file))))
}
