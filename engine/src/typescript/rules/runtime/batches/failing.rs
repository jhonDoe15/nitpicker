//! `failing-operations.mts`: calls in a batch callback that read a file or parse text and can fail for one
//! input. The calls are matched by name; no file is read.
use super::inputs::callee_name;
use crate::typescript::rules::runtime::walk::{name_of, walk};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const READS: &[&str] = &["readFile", "readFileSync"];
const PARSER_MODULES: &[&str] = &[
    "yaml",
    "js-yaml",
    "toml",
    "@iarna/toml",
    "smol-toml",
    "json5",
    "acorn",
    "espree",
    "esprima",
    "@babel/parser",
    "@typescript-eslint/parser",
    "@typescript-eslint/typescript-estree",
];
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

pub fn imported_name(specifier: Node) -> Option<String> {
    let imported = specifier.node("imported")?;
    if imported.is("Identifier") {
        name_of(Some(imported))
    } else {
        imported.text("value").map(Cow::into_owned)
    }
}

fn imported_from_parser(call: Node, local: &str, member: bool) -> bool {
    let Some(program) = call.ancestors().find(|ancestor| ancestor.is("Program")) else {
        return false;
    };
    program.nodes("body").into_iter().any(|statement| {
        statement.is("ImportDeclaration")
            && statement
                .node("source")
                .and_then(|source| source.text("value"))
                .is_some_and(|value| PARSER_MODULES.contains(&value.as_ref()))
            && statement.nodes("specifiers").into_iter().any(|specifier| {
                name_of(specifier.node("local")).as_deref() == Some(local)
                    && (member
                        || (specifier.is("ImportSpecifier") && imported_name(specifier).as_deref() == Some("parse")))
            })
    })
}

fn is_failing_parse(call: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    if callee.is("Identifier") {
        return name_of(Some(callee)).is_some_and(|name| imported_from_parser(call, &name, false));
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return false;
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    let object = callee.node("object").filter(|object| object.is("Identifier"));
    property.is_some_and(|property| name_of(Some(property)).as_deref() == Some("parse"))
        && object
            .and_then(|object| name_of(Some(object)))
            .is_some_and(|name| name == "JSON" || imported_from_parser(call, &name, true))
}

fn is_failing_call(call: Node) -> bool {
    call.node("callee")
        .and_then(callee_name)
        .is_some_and(|name| READS.contains(&name.as_str()))
        || is_failing_parse(call)
}

fn is_handled(call: Node, within: Node) -> bool {
    call.ancestors().any(|ancestor| {
        within.contains(ancestor)
            && (ancestor.is("TryStatement")
                && ancestor.node("handler").is_some()
                && ancestor.node("block").is_some_and(|block| block.contains(call))
                || ancestor.is("CallExpression") && handles_promise(ancestor, call))
    })
}

fn handles_promise(outer: Node, call: Node) -> bool {
    let Some(callee) = outer.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let name = callee_name(callee);
    matches!(name.as_deref(), Some("catch" | "then"))
        && (outer.list("arguments").len() > 1 || name.as_deref() == Some("catch"))
        && callee.node("object").is_some_and(|object| object.contains(call))
}

/// `unhandledFailingCall`: the first failing call of the callback's own code that nothing around it handles.
pub fn unhandled_failing_call(callback: Node<'_>) -> Option<Node<'_>> {
    let body = callback.node("body")?;
    walk(body, |node| FUNCTIONS.contains(&node.kind()))
        .into_iter()
        .filter(|node| node.is("CallExpression"))
        .find(|call| is_failing_call(*call) && !is_handled(*call, callback))
}
