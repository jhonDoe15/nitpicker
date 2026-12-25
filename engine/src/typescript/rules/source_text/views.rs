//! `source-text-views`: what holds raw source text, which patterns name a keyword, and which calls mask comments
//! and strings first.
use crate::typescript::rules::handlers::walk::chain_of;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::temp_staging::{find_variable, resolve_from};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const MAX_MASKING_DEPTH: usize = 6;
const KEYWORDS: &str = "abstract|async|await|case|catch|class|const|def|elif|enum|export|extends|final|finally|fun|func|function|implements|import|instanceof|interface|package|private|protected|public|require|return|static|struct|switch|synchronized|throw|throws|try|typeof|yield";
const SOURCE_NAMES: [&str; 4] = ["source", "sourceText", "sourceCode", "sourceContent"];
const FILE_READS: [&str; 3] = ["readFileSync", "readFile", "readText"];
const PATH_JOINS: [&str; 2] = ["join", "resolve"];
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];
/// `\w` of a JavaScript pattern with the `i` and `u` flags: ASCII word characters, which case folding widens to ſ and K.
const WORD: &str = "[0-9A-Za-z_]";

static KEYWORD_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\\b(?:\((?:\?:)?)?(?:{KEYWORDS})(?:\\b|\\s|\\\(|[|)])")).expect("pattern"));
static SOURCE_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?:java|ts|tsx|mts|cts|js|jsx|mjs|cjs|py|kt|go)$").expect("pattern"));
static MASKING_HELPER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)(?:strip|mask|blank){WORD}*(?:comment|string|literal)|removeComments|tokeni[sz]e|^lex"
    ))
    .expect("pattern")
});
static LEXING: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z]Lex").expect("pattern"));
static MASKING_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)^(?:strip|mask|blank|parse)").expect("pattern"));

/// `textOf(nameOf(node))`: a missing name reads as "undefined".
fn name_text(node: Option<Node>) -> String {
    name_of(node).unwrap_or_else(|| "undefined".to_string())
}

/// `resolveConstant(context, node)`.
fn resolve_constant<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    resolve_from(scopes, Some(node), 0).unwrap_or(node)
}

fn reg_exp_argument(target: Node) -> Option<String> {
    let created = (target.is("NewExpression") || target.is("CallExpression"))
        && target
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("RegExp"));
    if created {
        string_value(target.list("arguments").first().copied().flatten())
    } else {
        None
    }
}

/// `regexPattern`: the source of a regular expression literal or of `new RegExp('...')`, through constants.
pub fn regex_pattern(scopes: &Scopes, node: Node) -> Option<String> {
    let target = resolve_constant(scopes, node);
    if target.is("Literal")
        && let Value::Node(regex) = target.get("regex")
    {
        return target
            .view
            .at(regex)
            .text("pattern")
            .map(|pattern| pattern.into_owned());
    }
    reg_exp_argument(target)
}

pub fn has_keyword(pattern: &str) -> bool {
    KEYWORD_PATTERN.is_match(pattern)
}

fn to_string_receiver(node: Node) -> Option<Node> {
    let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let plain = node.is("CallExpression")
        && node.list("arguments").is_empty()
        && name_of(callee.node("property")).as_deref() == Some("toString");
    if plain { callee.node("object") } else { None }
}

fn peeled(node: Node) -> Option<Node> {
    if node.is("AwaitExpression") {
        return node.node("argument");
    }
    if node.is("TSAsExpression") || node.is("TSNonNullExpression") || node.is("ChainExpression") {
        return node.node("expression");
    }
    to_string_receiver(node)
}

fn peel(node: Node) -> Node {
    chain_of(Some(node), peeled).last().copied().unwrap_or(node)
}

fn last_join_argument(node: Node) -> Option<Node> {
    let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let joins = node.is("CallExpression") && PATH_JOINS.contains(&name_text(callee.node("property")).as_str());
    if joins {
        node.list("arguments").last().copied().flatten()
    } else {
        None
    }
}

fn path_text(node: Option<Node>) -> Option<String> {
    let last = chain_of(node, last_join_argument).last().copied();
    if let Some(template) = last.filter(|last| last.is("TemplateLiteral")) {
        let quasi = template.nodes("quasis").last().copied()?;
        return match quasi.get("value") {
            Value::Node(index) => quasi.view.at(index).text("cooked").map(|cooked| cooked.into_owned()),
            _ => None,
        };
    }
    string_value(last)
}

fn callee_node(node: Node) -> Option<Node> {
    let callee = node.node("callee")?;
    if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    }
}

fn callee_name(node: Node) -> String {
    name_text(callee_node(node))
}

fn reads_source_file(node: Node) -> bool {
    let call = peel(node);
    call.is("CallExpression")
        && FILE_READS.contains(&callee_name(call).as_str())
        && SOURCE_FILE.is_match(
            &path_text(call.list("arguments").first().copied().flatten()).unwrap_or_else(|| "undefined".to_string()),
        )
}

fn is_masking_helper(name: &str) -> bool {
    MASKING_HELPER.is_match(name) || LEXING.is_match(name)
}

fn is_json_call(node: Node) -> bool {
    node.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression") && name_of(callee.node("object")).as_deref() == Some("JSON")
    })
}

fn masking_children(value: Option<Node>) -> Vec<Option<Node>> {
    let Some(value) = value else { return Vec::new() };
    if value.is("MemberExpression") {
        return vec![value.node("object")];
    }
    if !value.is("CallExpression") {
        return Vec::new();
    }
    let callee = value.node("callee").filter(|callee| callee.is("MemberExpression"));
    callee
        .map(|callee| callee.node("object"))
        .into_iter()
        .chain(value.list("arguments"))
        .collect()
}

fn is_masking_value(value: Option<Node>) -> bool {
    value.is_some_and(|value| {
        let name = callee_name(value);
        value.is("CallExpression")
            && ((MASKING_VALUE.is_match(&name) && !is_json_call(value)) || is_masking_helper(&name))
    })
}

fn passes_through_masking(scopes: &Scopes, start: Option<Node>) -> bool {
    let mut pending: Vec<(Option<Node>, usize)> = vec![(start, 0)];
    let mut seen = HashSet::new();
    let mut index = 0;
    while index < pending.len() {
        let (node, depth) = pending[index];
        index += 1;
        let Some(node) = node.filter(|node| depth <= MAX_MASKING_DEPTH && !seen.contains(&node.index)) else {
            continue;
        };
        seen.insert(node.index);
        let value = chain_of(Some(resolve_constant(scopes, node)), peeled).last().copied();
        if is_masking_value(value) {
            return true;
        }
        pending.extend(masking_children(value).into_iter().map(|child| (child, depth + 1)));
    }
    false
}

fn function_name(function: Node) -> Option<String> {
    if function.is("FunctionDeclaration") {
        return name_of(function.node("id"));
    }
    let parent = function.parent()?;
    if parent.is("VariableDeclarator") {
        return name_of(parent.node("id"));
    }
    if parent.is("MethodDefinition") || parent.is("Property") {
        name_of(parent.node("key"))
    } else {
        None
    }
}

/// `parameterSlot`: the function a parameter belongs to, by name, and its position.
fn parameter_slot(scopes: &Scopes, text: Node) -> Option<(String, usize)> {
    let definition = scopes.defs(find_variable(scopes, text)?).into_iter().next()?;
    let function = Some(definition.node)
        .filter(|node| definition.kind == DefKind::Parameter && FUNCTIONS.contains(&node.kind()))?;
    let name = text.name()?;
    let index = function
        .list("params")
        .iter()
        .position(|param| param.is_some_and(|param| param.is("Identifier") && param.name() == Some(name.clone())))?;
    Some((function_name(function)?, index))
}

fn masked_parameter(scopes: &Scopes, program: Node, text: Node) -> bool {
    let Some((owner, index)) = parameter_slot(scopes, text) else {
        return false;
    };
    let calls: Vec<Node> = std::iter::once(program)
        .chain(program.subtree())
        .filter(|candidate| {
            candidate.is("CallExpression") && name_of(callee_node(*candidate)).as_deref() == Some(owner.as_str())
        })
        .collect();
    !calls.is_empty()
        && calls
            .iter()
            .all(|call| passes_through_masking(scopes, call.list("arguments").get(index).copied().flatten()))
}

/// `holdsSourceText`: a variable named for source text that no masking call fed, or a read of a source file.
pub fn holds_source_text(scopes: &Scopes, program: Node, node: Node) -> bool {
    let text = peel(node);
    if text.is("Identifier") && text.name().is_some_and(|name| SOURCE_NAMES.contains(&name.as_ref())) {
        return !(masked_parameter(scopes, program, text) || passes_through_masking(scopes, Some(text)));
    }
    let resolved = if text.is("Identifier") {
        resolve_constant(scopes, text)
    } else {
        text
    };
    reads_source_file(resolved)
}

/// `skipsCommentsIn`: a call to a masking helper anywhere in the function.
pub fn skips_comments_in(scope: Node) -> bool {
    std::iter::once(scope)
        .chain(scope.subtree())
        .any(|node| (node.is("CallExpression") || node.is("NewExpression")) && is_masking_helper(&callee_name(node)))
}
