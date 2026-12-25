//! What a name stands for: the value it is set to, the item of a loop, or what a function is given for it.
use super::super::growth::handed_on::ITEM_FIRST;
use super::super::growth::is_grown_anywhere;
use super::super::stated::is_stated_short;
use super::super::ways::{ANY_MEMBER, Asked, At, Next, Search};
use super::{imported_step, key_of};
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, outer_of};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::declared::annotation_of;
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::eslint_references;

/// The step to a value that a pattern falls back from: no list or object has it, so only a stated type answers.
const DEFAULTED: &str = "=";

fn inner_patterns(pattern: Node) -> Vec<(Node, String)> {
    match pattern.kind() {
        "AssignmentPattern" => pattern
            .node("left")
            .map(|left| (left, DEFAULTED.to_string()))
            .into_iter()
            .collect(),
        "ObjectPattern" => pattern
            .nodes("properties")
            .into_iter()
            .filter_map(|property| Some((property.node("value")?, key_of(property)?)))
            .collect(),
        _ => Vec::new(),
    }
}

/// `pathTo`: the members read from the whole pattern to give the name its value.
fn path_to(name: Node, whole: Node) -> Option<Vec<String>> {
    let mut patterns = vec![(whole, Vec::new())];
    while let Some((pattern, path)) = patterns.pop() {
        if pattern.is("Identifier") && pattern.start() == name.start() {
            return Some(path);
        }
        patterns.extend(
            inner_patterns(pattern)
                .into_iter()
                .map(|(inner, step)| (inner, path.iter().cloned().chain([step]).collect())),
        );
    }
    None
}

/// `functionBinding`: the name a function is called by in its file.
fn binding_of(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

fn is_private(function: Node) -> bool {
    let declaration = if function.is("FunctionDeclaration") {
        Some(function)
    } else {
        function.parent().and_then(|parent| parent.parent())
    };
    let holder = declaration.and_then(|declaration| declaration.parent());
    !holder.is_some_and(|holder| holder.is("ExportNamedDeclaration") || holder.is("ExportDefaultDeclaration"))
}

fn argument_at<'v>(used: Node<'v>, index: usize) -> Option<Node<'v>> {
    let call = used
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(used))?;
    let given = call.nodes("arguments");
    let given = given.get(..=index)?;
    given
        .iter()
        .all(|argument| !argument.is("SpreadElement"))
        .then(|| given[index])
}

fn given_by_callers<'v>(search: Search<'_, '_, 'v, '_>, function: Node<'v>, index: usize, path: &[String]) -> Next<'v> {
    let name = binding_of(function).filter(|_| is_private(function))?;
    let symbol = variable_of(search.module.scopes, name)?;
    let references = eslint_references(search.module.scopes, symbol)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|used| *used != name);
    let given: Vec<At> = references
        .map(|used| {
            argument_at(used, index).map(|node| At {
                node,
                path: path.to_vec(),
            })
        })
        .collect::<Option<_>>()?;
    (!given.is_empty()).then_some(given)
}

fn given_by_list<'v>(function: Node<'v>, index: usize, path: &[String]) -> Next<'v> {
    let call = outer_of(function)
        .parent()
        .filter(|call| index == 0 && call.is("CallExpression"))?;
    let list = called_member(call)
        .filter(|list| member_name(*list).is_some_and(|name| ITEM_FIRST.contains(&name.as_str())))?;
    let path = std::iter::once(ANY_MEMBER.to_string())
        .chain(path.iter().cloned())
        .collect();
    Some(vec![At {
        node: list.node("object")?,
        path,
    }])
}

fn is_stated(search: Search, pattern: Node, read: &[String], path: &[String]) -> bool {
    let named = if pattern.is("AssignmentPattern") {
        pattern.node("left")
    } else {
        Some(pattern)
    };
    let path = read
        .iter()
        .filter(|step| *step != DEFAULTED)
        .chain(path)
        .cloned()
        .collect();
    named
        .and_then(annotation_of)
        .is_some_and(|node| is_stated_short(search.module, At { node, path }, &Asked::default()))
}

fn parameter_step<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>, definition: &Def<'v>) -> Next<'v> {
    let function = Some(definition.node).filter(|function| is_function(*function))?;
    let params = function.list("params");
    let (index, pattern, read) = params
        .into_iter()
        .enumerate()
        .find_map(|(index, pattern)| Some((index, pattern?, path_to(definition.name, pattern?)?)))?;
    if is_stated(search, pattern, &read, &at.path) {
        return Some(Vec::new());
    }
    let path: Vec<String> = read.into_iter().chain(at.path.iter().cloned()).collect();
    given_by_list(function, index, &path).or_else(|| given_by_callers(search, function, index, &path))
}

fn variable_step<'v>(at: &At<'v>, definition: &Def<'v>) -> Next<'v> {
    let declarator = definition.node;
    let read = path_to(definition.name, declarator.node("id")?)?;
    let list = declarator
        .parent()
        .filter(|list| list.text("kind").as_deref() == Some("const"))?;
    let path = read.into_iter().chain(at.path.iter().cloned());
    let turns = list
        .parent()
        .filter(|turns| turns.is("ForOfStatement") && turns.node("left") == Some(list));
    if let Some(turns) = turns {
        return Some(vec![At {
            node: turns.node("right")?,
            path: std::iter::once(ANY_MEMBER.to_string()).chain(path).collect(),
        }]);
    }
    Some(vec![At {
        node: declarator.node("init")?,
        path: path.collect(),
    }])
}

/// `identifierStep`.
pub fn identifier_step<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>, node: Node<'v>) -> Next<'v> {
    let found = defs(search.module.scopes, node);
    let [definition] = found.as_slice() else { return None };
    if is_grown_anywhere(search.module.scopes, node) {
        return None;
    }
    match definition.kind {
        DefKind::Parameter => parameter_step(search, at, definition),
        DefKind::ImportBinding => imported_step(search, node, &at.path)?,
        DefKind::Variable => variable_step(at, definition),
        _ => None,
    }
}
