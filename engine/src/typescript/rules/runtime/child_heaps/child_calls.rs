//! `child-calls.mts`: the command, arguments and options of the calls that start a child process.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::support::view::{Node, Value, View};
use regex::Regex;
use std::sync::LazyLock;

const CHILD_STARTS: [&str; 6] = ["spawn", "spawnSync", "execFile", "execFileSync", "execa", "execaSync"];

static FLAG_NAMES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)flag|option|opts|args?$|jvm|gc|heap").expect("pattern"));

pub struct ChildCall<'v> {
    pub command: Option<Node<'v>>,
    pub args: Option<Node<'v>>,
    pub options: Option<Node<'v>>,
}

/// The patterns that tell a command: its text as a path, or the name that holds it.
pub struct Patterns<'a> {
    pub path: &'a Regex,
    pub name: &'a Regex,
}

/// `childStarts`: the calls of the functions that start a child process.
pub fn child_start_calls(view: &View) -> Vec<Node<'_>> {
    let bindings = subprocess_bindings(view.program());
    let starts = |node: &Node| {
        let method = node.node("callee").and_then(|callee| callee_method(callee, &bindings));
        node.is("CallExpression") && method.is_some_and(|method| CHILD_STARTS.contains(&method.as_str()))
    };
    view.nodes().filter(starts).collect()
}

fn options_argument(node: Option<Node>) -> Option<Node> {
    node.filter(|node| {
        !matches!(
            node.kind(),
            "SpreadElement" | "ArrowFunctionExpression" | "FunctionExpression"
        )
    })
}

/// `childCall`.
pub fn child_call<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> ChildCall<'v> {
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten();
    let list = env
        .resolve_constant(argument(1))
        .filter(|list| list.is("ArrayExpression"));
    match list {
        Some(args) => ChildCall {
            command: argument(0),
            args: Some(args),
            options: options_argument(argument(2)),
        },
        None => ChildCall {
            command: argument(0),
            args: None,
            options: options_argument(argument(1)),
        },
    }
}

/// `staticText`: the string a literal or a plain template stands for, through constants.
pub fn static_text<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<String> {
    let value = env.resolve_constant(node)?;
    if value.is("Literal") {
        return matches!(value.get("value"), Value::Text(..))
            .then(|| value.text("value").map(|text| text.into_owned()))
            .flatten();
    }
    if !value.is("TemplateLiteral") {
        return None;
    }
    let cooked = |quasi: Node| match quasi.get("value") {
        Value::Node(index) => value
            .view
            .at(index)
            .text("cooked")
            .map(|text| text.into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    };
    Some(value.nodes("quasis").into_iter().map(cooked).collect())
}

fn name_of(node: Option<Node>) -> String {
    node.and_then(|node| node.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

/// `isCommand`: a command whose text matches the path pattern, or whose name matches the name pattern.
pub fn is_command<'v>(env: Env<'_, '_, 'v>, command: Option<Node<'v>>, patterns: &Patterns) -> bool {
    if let Some(text) = static_text(env, command) {
        return patterns.path.is_match(&text);
    }
    let name = command.map(|command| {
        if command.is("MemberExpression") {
            command.node("property")
        } else {
            Some(command)
        }
    });
    patterns.name.is_match(&name_of(name.flatten()))
}

/// `argumentTexts`: the text of every argument that is not spread, empty for the ones that are not static.
pub fn argument_texts<'v>(env: Env<'_, '_, 'v>, args: Node<'v>) -> Vec<String> {
    let elements = args
        .list("elements")
        .into_iter()
        .flatten()
        .filter(|element| !element.is("SpreadElement"));
    elements
        .map(|element| static_text(env, Some(element)).unwrap_or_default())
        .collect()
}

/// `staticArguments`: the text of every argument, `None` when one is spread or may hold flags that are not static.
pub fn static_arguments<'v>(env: Env<'_, '_, 'v>, args: Node<'v>) -> Option<Vec<String>> {
    args.list("elements")
        .into_iter()
        .map(|element| {
            let element = element.filter(|element| !element.is("SpreadElement"))?;
            let named = if element.is("MemberExpression") {
                element.node("property")
            } else {
                Some(element)
            };
            static_text(env, Some(element)).or_else(|| (!FLAG_NAMES.is_match(&name_of(named))).then(String::new))
        })
        .collect()
}
