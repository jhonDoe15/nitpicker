//! `preserve-caught-error`: a new error thrown in a catch clause without the caught error as its `cause`.
use super::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use serde_json::Value as Json;

const RULE: &str = "eslint/preserve-caught-error";
const BUILT_IN_ERRORS: [&str; 8] = [
    "Error",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "AggregateError",
];
const FUNCTION_BOUNDARIES: [&str; 4] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "StaticBlock",
];
const MISSING_CAUSE: &str = "There is no `cause` attached to the symptom error being thrown.";
const INCORRECT_CAUSE: &str = "The symptom error is being thrown with an incorrect `cause`.";
const MISSING_PARAM: &str = "The caught error is not accessible because the catch clause lacks the error parameter. Start referencing the caught error using the catch parameter.";
const PARTIALLY_LOST: &str =
    "Re-throws cannot preserve the caught error as a part of it is being lost due to destructuring.";
const SHADOWED: &str =
    "The caught error is being attached as `cause`, but is shadowed by a closer scoped redeclaration.";

struct Options {
    require_catch_parameter: bool,
    error_classes: Vec<(String, i64)>,
}

fn options_of(list: &[Json]) -> Options {
    let first = list.first().and_then(Json::as_object);
    let flag = first
        .and_then(|fields| fields.get("requireCatchParameter"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let mut error_classes: Vec<(String, i64)> = Vec::new();
    for item in first
        .and_then(|fields| fields.get("errorClassNames"))
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let entry = match item {
            Json::String(name) => (name.clone(), 2),
            Json::Object(fields) => {
                let name = fields
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_string();
                (name, fields.get("argumentPosition").and_then(Json::as_i64).unwrap_or(0))
            }
            _ => continue,
        };
        match error_classes.iter_mut().find(|(name, _)| *name == entry.0) {
            Some(kept) => kept.1 = entry.1,
            None => error_classes.push(entry),
        }
    }
    Options {
        require_catch_parameter: flag,
        error_classes,
    }
}

fn parent_catch(node: Node) -> Option<Node> {
    let mut current = Some(node);
    while let Some(at) = current {
        if at.is("CatchClause") {
            return Some(at);
        }
        if FUNCTION_BOUNDARIES.contains(&at.kind()) {
            return None;
        }
        current = at.parent();
    }
    None
}

fn is_built_in_global_error(scopes: &Scopes, callee: Node) -> bool {
    callee.is("Identifier")
        && callee
            .name()
            .is_some_and(|name| BUILT_IN_ERRORS.contains(&name.as_ref()))
        && scopes.referenced(callee).is_none()
        && callee
            .name()
            .is_none_or(|name| !declared_for_scope_manager(scopes, &name, callee))
}

/// A binding oxc leaves a value reference unresolved to but oxlint's scope manager does not: an `import type`, or a
/// type declared at the top level of a script, which declares the name in the global scope.
fn declared_for_scope_manager(scopes: &Scopes, name: &str, callee: Node) -> bool {
    scopes.variable_by_name(name, callee.start()).is_some_and(|symbol| {
        scopes.is_import(symbol) || (scopes.is_top_level(symbol) && !is_module(callee.view.program()))
    })
}

fn is_module(program: Node) -> bool {
    program.nodes("body").iter().any(|statement| {
        matches!(
            statement.kind(),
            "ImportDeclaration"
                | "ExportNamedDeclaration"
                | "ExportDefaultDeclaration"
                | "ExportAllDeclaration"
                | "TSExportAssignment"
        )
    })
}

fn class_name(callee: Node) -> Option<String> {
    let target = if callee.is("MemberExpression") && !callee.flag("computed") {
        callee.node("property")?
    } else {
        callee
    };
    target
        .is("Identifier")
        .then(|| target.name().map(|name| name.into_owned()))
        .flatten()
}

enum Cause<'v> {
    Unknown,
    Missing,
    Given { value: Node<'v> },
}

fn static_key(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(|name| name.into_owned());
    }
    match key.kind() {
        "Literal" => key.text("value"),
        "TemplateLiteral" if key.nodes("expressions").is_empty() && key.nodes("quasis").len() == 1 => {
            match key.nodes("quasis")[0].get("value") {
                Value::Node(index) => key.view.at(index).text("cooked"),
                _ => None,
            }
        }
        _ => None,
    }
    .map(|text| text.into_owned())
}

fn error_cause(thrown: Node<'_>, options_index: i64) -> Cause<'_> {
    let arguments = thrown.list("arguments");
    let spread = arguments
        .iter()
        .position(|argument| argument.is_some_and(|argument| argument.is("SpreadElement")));
    if spread.is_some_and(|at| at as i64 <= options_index) {
        return Cause::Unknown;
    }
    let Some(Some(options)) = usize::try_from(options_index)
        .ok()
        .and_then(|at| arguments.get(at))
        .copied()
    else {
        return Cause::Missing;
    };
    if !options.is("ObjectExpression") {
        return Cause::Unknown;
    }
    let properties = options.nodes("properties");
    if properties.iter().any(|property| property.is("SpreadElement")) {
        return Cause::Unknown;
    }
    let causes: Vec<Node> = properties
        .into_iter()
        .filter(|property| static_key(*property).as_deref() == Some("cause"))
        .collect();
    match causes.last().and_then(|property| property.node("value")) {
        Some(value) => Cause::Given { value },
        None => Cause::Missing,
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let Some(list) = super::options(context, RULE) else {
        return;
    };
    let options = options_of(&list);
    let mut found = Vec::new();
    for throw in view.program().subtree().filter(|node| node.is("ThrowStatement")) {
        if let Some(report) = verdict(scopes, &options, throw) {
            found.push(report);
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.0, Some(node.1), message.to_string());
    }
}

fn verdict(scopes: &Scopes, options: &Options, throw: Node) -> Option<((u32, u32), &'static str)> {
    let catch = parent_catch(throw)?;
    let thrown = throw
        .node("argument")
        .filter(|argument| matches!(argument.kind(), "NewExpression" | "CallExpression"))?;
    let callee = thrown.node("callee")?;
    let built_in = is_built_in_global_error(scopes, callee);
    let name = class_name(callee);
    let custom = name
        .as_ref()
        .and_then(|name| options.error_classes.iter().find(|(class, _)| class == name));
    if !built_in && custom.is_none() {
        return None;
    }
    let span = |node: Node| (node.start(), node.end());
    let param = catch.node("param");
    if param.is_some_and(|param| !param.is("Identifier")) {
        return Some((span(catch), PARTIALLY_LOST));
    }
    let Some(caught) = param else {
        return options.require_catch_parameter.then_some((span(throw), MISSING_PARAM));
    };
    let options_index = if built_in {
        if name.as_deref() == Some("AggregateError") {
            2
        } else {
            1
        }
    } else {
        custom.map_or(0, |(_, position)| position - 1)
    };
    let value = match error_cause(thrown, options_index) {
        Cause::Unknown => return None,
        Cause::Missing => return Some((span(throw), MISSING_CAUSE)),
        Cause::Given { value } => value,
    };
    let caught_name = caught.name()?;
    if !(value.is("Identifier") && value.name() == Some(caught_name.clone())) {
        return Some((span(value), INCORRECT_CAUSE));
    }
    let declared = scopes.find_by_name(&caught_name, throw);
    let is_param = declared.is_some_and(|symbol| scopes.declared_named(caught) == Some(symbol));
    (!is_param).then_some((span(throw), SHADOWED))
}
