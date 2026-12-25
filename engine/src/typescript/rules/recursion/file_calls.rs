//! `recursion/graph/file-calls.mts`: the module-level functions and class members of a file, keyed by owner and
//! name, and the key a call reaches.
use crate::typescript::rules::support::view::Node;
use std::collections::{HashMap, HashSet};

const MODULE: &str = "";
const CALLABLES: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];

pub struct FileFunction<'v> {
    pub key: String,
    pub name: String,
    pub node: Node<'v>,
    pub owner: String,
    pub params: Vec<String>,
}

pub fn is_callable(node: Option<Node>) -> bool {
    node.is_some_and(|node| CALLABLES.contains(&node.kind()))
}

pub fn is_module_level(statement: Option<Node>) -> bool {
    statement.is_some_and(|statement| statement.is("Program") || statement.is("ExportNamedDeclaration"))
}

fn param_names(function: Node) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for param in function.nodes("params") {
        let inner = if param.is("AssignmentPattern") {
            param.node("left")
        } else {
            Some(param)
        };
        let named = if inner.is_some_and(|inner| inner.is("TSParameterProperty")) {
            inner.and_then(|inner| inner.node("parameter"))
        } else {
            inner
        };
        if let Some(name) = named.and_then(|named| named.name()) {
            if !names.iter().any(|known| *known == name) {
                names.push(name.into_owned());
            }
        }
    }
    names
}

fn entry<'v>(owner: &str, name: &str, node: Node<'v>) -> FileFunction<'v> {
    FileFunction {
        key: format!("{owner}#{name}"),
        name: name.to_string(),
        node,
        owner: owner.to_string(),
        params: param_names(node),
    }
}

fn class_name(body: Node) -> String {
    let parent = body.parent();
    let name = parent
        .and_then(|parent| parent.node("id"))
        .and_then(|id| id.name())
        .map_or_else(|| "class".to_string(), |name| name.into_owned());
    format!("{name}@{}", parent.map_or(0, |parent| parent.start()))
}

fn member_entry<'v>(member: Node<'v>, owner: &str) -> Option<FileFunction<'v>> {
    let is_member = member.is("MethodDefinition") || member.is("PropertyDefinition");
    let name = member
        .node("key")
        .filter(|_| is_member && !member.flag("computed"))
        .and_then(|key| key.name())?;
    let value = member.node("value").filter(|value| is_callable(Some(*value)))?;
    Some(entry(owner, &name, value))
}

fn module_entry(node: Node) -> Option<FileFunction> {
    if node.is("FunctionDeclaration") {
        let name = node
            .node("id")
            .and_then(|id| id.name())
            .filter(|_| is_module_level(node.parent()))?;
        return Some(entry(MODULE, &name, node));
    }
    let declaration = node.parent().filter(|_| node.is("VariableDeclarator"))?;
    let id = node
        .node("id")
        .filter(|id| id.is("Identifier") && is_module_level(declaration.parent()))?;
    let init = node.node("init").filter(|init| is_callable(Some(*init)))?;
    Some(entry(MODULE, &id.name()?, init))
}

/// The functions a call graph of the file joins; a later function with the same key takes the earlier one's place.
pub fn functions_of<'v>(program: Node<'v>) -> Vec<FileFunction<'v>> {
    let mut functions: Vec<FileFunction> = Vec::new();
    let mut places: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for node in program.descendants() {
        let found: Vec<FileFunction> = if node.is("ClassBody") {
            let owner = class_name(node);
            node.nodes("body")
                .into_iter()
                .filter_map(|member| member_entry(member, &owner))
                .collect()
        } else {
            module_entry(node).into_iter().collect()
        };
        for function in found {
            match places.get(&function.key) {
                Some(place) => functions[*place] = function,
                None => {
                    places.insert(function.key.clone(), functions.len());
                    functions.push(function);
                }
            }
        }
    }
    functions
}

pub fn called_key(call: Node, owner: &str) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return Some(format!("{MODULE}#{}", callee.name()?));
    }
    let on_this = callee.is("MemberExpression")
        && callee.node("object").is_some_and(|object| object.is("ThisExpression"))
        && !callee.flag("computed");
    let property = callee
        .node("property")
        .and_then(|property| property.name())
        .map_or_else(|| "undefined".to_string(), |name| name.into_owned());
    on_this.then(|| format!("{owner}#{property}"))
}

/// The keys of the file's functions a function reaches by a call, or by passing a module-level name as an argument.
pub fn calls_of(function: &FileFunction, keys: &HashSet<String>) -> HashSet<String> {
    let Some(body) = function.node.node("body") else {
        return HashSet::new();
    };
    let mut found = HashSet::new();
    for node in body.descendants().into_iter().filter(|node| node.is("CallExpression")) {
        let passed = node
            .nodes("arguments")
            .into_iter()
            .filter(|argument| argument.is("Identifier"))
            .filter_map(|argument| argument.name().map(|name| format!("{MODULE}#{name}")));
        for key in called_key(node, &function.owner).into_iter().chain(passed) {
            if keys.contains(&key) {
                found.insert(key);
            }
        }
    }
    found
}

/// The file's functions in the order the call graph joins them, and the keys each one reaches.
pub fn file_calls<'v>(program: Node<'v>) -> (Vec<FileFunction<'v>>, HashMap<String, HashSet<String>>) {
    let functions = functions_of(program);
    let keys: HashSet<String> = functions.iter().map(|function| function.key.clone()).collect();
    let calls = functions
        .iter()
        .map(|function| (function.key.clone(), calls_of(function, &keys)))
        .collect();
    (functions, calls)
}

/// Every key reachable from `start` through one or more calls; `start` is in it only when it reaches itself.
pub fn reachable(calls: &HashMap<String, HashSet<String>>, start: &str) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut pending: Vec<&String> = calls.get(start).into_iter().flatten().collect();
    while let Some(key) = pending.pop() {
        if seen.insert(key.clone()) {
            pending.extend(calls.get(key).into_iter().flatten());
        }
    }
    seen
}

pub fn is_recursive(calls: &HashMap<String, HashSet<String>>, key: &str) -> bool {
    reachable(calls, key).contains(key)
}

/// `receiver.method(...)`: the receiver is the field name for `this.field.method()`, else the object's name.
pub fn method_call(node: Node) -> Option<(String, String)> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    let object = callee.node("object")?;
    let receiver_node =
        if object.is("MemberExpression") && object.node("object").is_some_and(|inner| inner.is("ThisExpression")) {
            object.node("property")
        } else {
            Some(object)
        };
    let receiver = receiver_node
        .and_then(|receiver| receiver.name())
        .map_or_else(String::new, |name| name.into_owned());
    let method = callee
        .node("property")
        .and_then(|property| property.name())
        .map_or_else(|| "undefined".to_string(), |name| name.into_owned());
    Some((receiver, method))
}
