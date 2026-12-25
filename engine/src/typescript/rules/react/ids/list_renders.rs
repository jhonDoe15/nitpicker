//! `ids/list-renders.mts`: which elements are rendered once per item, and under which name a component is exported.
use crate::typescript::rules::react::{is_function, name_of, string_of};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const LIST_METHODS: [&str; 2] = ["map", "flatMap"];
const EQUALITY_OPERATORS: [&str; 4] = ["==", "===", "!=", "!=="];

/// `literalText`: the text of a string literal or of a template without substitutions, through a JSX container.
pub fn literal_text(node: Option<Node>) -> Option<String> {
    let node = node?;
    let node = if node.is("JSXExpressionContainer") {
        node.node("expression")?
    } else {
        node
    };
    if node.is("TemplateLiteral") && node.list("expressions").is_empty() {
        let quasi = node.nodes("quasis").into_iter().next()?;
        let Value::Node(index) = quasi.get("value") else {
            return None;
        };
        return quasi.view.at(index).text("cooked").map(Cow::into_owned);
    }
    string_of(node)
}

fn is_list_callback(node: Node) -> bool {
    let Some(call) = node
        .parent()
        .filter(|call| is_function(node) && call.is("CallExpression"))
    else {
        return false;
    };
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let plain = callee.is("MemberExpression") && !callee.flag("computed");
    let method = if plain { name_of(callee.node("property")) } else { None };
    let argument = |index: usize| call.list("arguments").get(index).copied().flatten() == Some(node);
    let listed = method.as_deref().is_some_and(|method| LIST_METHODS.contains(&method)) && argument(0);
    let from =
        method.as_deref() == Some("from") && name_of(callee.node("object")).as_deref() == Some("Array") && argument(1);
    listed || from
}

fn tests_equality(test: Node) -> bool {
    let mut pending = vec![test];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        if current.is("BinaryExpression")
            && current
                .text("operator")
                .is_some_and(|operator| EQUALITY_OPERATORS.contains(&operator.as_ref()))
        {
            return true;
        }
        if current.is("LogicalExpression") {
            pending.extend(current.node("left"));
            pending.extend(current.node("right"));
        }
    }
    false
}

fn is_dispatch_branch(node: Node) -> bool {
    if node.is("SwitchCase") {
        return true;
    }
    (node.is("IfStatement") || node.is("ConditionalExpression")) && node.node("test").is_some_and(tests_equality)
}

/// `isRenderedPerItem`: a list callback surrounds the element with no dispatch branch between them.
pub fn is_rendered_per_item(element: Node) -> bool {
    let chain: Vec<Node> = element.ancestors().collect();
    let Some(index) = chain.iter().position(|node| is_list_callback(*node)) else {
        return false;
    };
    !chain[..index].iter().any(|node| is_dispatch_branch(*node))
}

fn exported_names(statement: Node) -> Vec<Option<String>> {
    let declaration = statement.node("declaration");
    match declaration {
        Some(function) if function.is("FunctionDeclaration") => vec![name_of(function.node("id"))],
        Some(variables) if variables.is("VariableDeclaration") => variables
            .nodes("declarations")
            .into_iter()
            .map(|declarator| name_of(declarator.node("id")))
            .collect(),
        _ => statement
            .nodes("specifiers")
            .into_iter()
            .map(|specifier| name_of(specifier.node("local")))
            .collect(),
    }
}

fn export_name_in(statement: Node, component: &str) -> Option<String> {
    if statement.is("ExportDefaultDeclaration") {
        let declared = statement.node("declaration")?;
        let name = if declared.has("id") {
            name_of(declared.node("id"))
        } else {
            name_of(Some(declared))
        };
        return (name.as_deref() == Some(component)).then(|| "default".to_string());
    }
    let named = statement.is("ExportNamedDeclaration")
        && exported_names(statement)
            .iter()
            .any(|name| name.as_deref() == Some(component));
    named.then(|| component.to_string())
}

/// `exportNameOf`: `default`, or the component's own name, when a top-level export names it.
pub fn export_name_of(program: Node, component: &str) -> Option<String> {
    program
        .nodes("body")
        .into_iter()
        .find_map(|statement| export_name_in(statement, component))
}
