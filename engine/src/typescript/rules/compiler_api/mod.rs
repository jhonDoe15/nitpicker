//! `require-compiler-file-name`: a call to the TypeScript compiler (`createSourceFile`, `transpileModule`, ...)
//! that leaves the file name out or fixes it to a literal while a variable of the enclosing functions holds one.
mod bindings;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use bindings::{Lookup, api_name, is_module_load};
use oxc_semantic::SymbolId;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const RULE: &str = "require-compiler-file-name";
const MESSAGE: &str = "This call to the TypeScript compiler leaves the file name out or fixes it to a literal, while the enclosing function has the real name. The compiler then treats every input as the same file: relative imports resolve against it (a file importing \"./module\" imports itself), and its extension picks TSX or the module format. Pass the real file name.";

static FILE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^_*[a-z]?(?:[Ff]ile(?:[Nn]ame|[Pp]ath)?|[Pp]ath)$").expect("pattern"));

fn is_string_literal(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        (node.is("Literal") && matches!(node.get("value"), Value::Text(..)))
            || (node.is("TemplateLiteral") && node.nodes("expressions").is_empty())
    })
}

fn is_file_type(scopes: &Scopes, symbol: SymbolId) -> bool {
    let Some(definition) = scopes.defs(symbol).into_iter().next() else {
        return false;
    };
    let annotation = definition
        .name
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"));
    annotation.is_some_and(|annotation| {
        annotation.is("TSTypeReference")
            && annotation
                .node("typeName")
                .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("File"))
    })
}

fn holds_file_name(scopes: &Scopes, symbol: SymbolId) -> bool {
    let loaded = scopes.defs(symbol).iter().any(|definition| {
        definition.kind == DefKind::ImportBinding
            || (definition.node.is("VariableDeclarator") && is_module_load(definition.node.node("init")))
    });
    FILE_NAME.is_match(scopes.name(symbol)) && !is_file_type(scopes, symbol) && !loaded
}

/// `hasFileNameInScope`: a variable of a scope between the call and the module (or global) scope holds a file name;
/// a class scope also holds the name of its class.
fn has_file_name_in_scope(scopes: &Scopes, call: Node) -> bool {
    let variables = scopes
        .visible_variables(call)
        .into_iter()
        .flatten()
        .any(|symbol| holds_file_name(scopes, symbol));
    variables
        || call.ancestors().any(|ancestor| {
            ancestor.is("ClassDeclaration")
                && ancestor
                    .node("id")
                    .and_then(|id| id.name())
                    .is_some_and(|name| FILE_NAME.is_match(&name))
        })
}

fn property_key(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(Cow::into_owned);
    }
    if !key.is("Literal") {
        return None;
    }
    let text = matches!(key.get("value"), Value::Text(..));
    Some(if text {
        key.text("value").map_or_else(String::new, Cow::into_owned)
    } else {
        String::new()
    })
}

fn options_drop_name(options: Node) -> bool {
    let properties = options.nodes("properties");
    if properties.iter().any(|property| !property.is("Property")) {
        return false;
    }
    let keys: Vec<Option<String>> = properties.iter().map(|property| property_key(*property)).collect();
    if keys.contains(&None) {
        return false;
    }
    match keys.iter().position(|key| key.as_deref() == Some("fileName")) {
        None => true,
        Some(index) => is_string_literal(properties[index].node("value")),
    }
}

fn drops_name(name: &str, arguments: &[Node]) -> bool {
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return false;
    }
    let argument = |index: usize| arguments.get(index).copied();
    match name {
        "transpileModule" => {
            argument(1).is_none_or(|options| options.is("ObjectExpression") && options_drop_name(options))
        }
        "createSourceFile" | "createLanguageServiceSourceFile" => is_string_literal(argument(0)),
        "transpile" => argument(2).is_none() || is_string_literal(argument(2)),
        _ => false,
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if !context.file.text.contains("typescript") {
        return;
    }
    let lookup = Lookup {
        semantic: context.semantic,
        scopes,
    };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(name) = call.node("callee").and_then(|callee| api_name(&lookup, callee, call)) else {
            continue;
        };
        if drops_name(&name, &call.nodes("arguments")) && has_file_name_in_scope(scopes, call) {
            found.push((call.start(), call.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
