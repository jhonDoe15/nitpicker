//! `require-staged-parent-node-modules`: a function that links or copies the entries of a listed folder into a
//! temporary folder, then runs a module-resolving tool there or writes a tsconfig there, with no sign of the parent
//! `node_modules` (a link to it, `NODE_PATH`, `typeRoots`, `paths`) in it or in its callers.
use super::tools::runs_resolving_tool;
use super::{in_temp, name_of_call, property_named, resolve_from, scope_of};
use crate::typescript::hashbang;
use crate::typescript::rules::Context;
use crate::typescript::rules::handlers::walk::enclosing_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::strings::is_space;
use oxc_ast::Comment;
use regex::Regex;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

const RULE: &str = "require-staged-parent-node-modules";
const MESSAGE: &str = "This links or copies the entries of a folder into a temporary folder and then runs a tool or writes a config there. Module resolution in the copy walks up from the temporary folder, not from the project, so packages installed in a parent node_modules (a hoisted workspace) are not found. Link each parent node_modules at the matching level above the copy, or run the tool in the project.";
const LINKERS: [&str; 6] = ["symlink", "symlinkSync", "cp", "cpSync", "copyFile", "copyFileSync"];
const LOOPS: [&str; 2] = ["forEach", "map"];
const SPAWNERS: [&str; 9] = [
    "spawn",
    "spawnSync",
    "exec",
    "execSync",
    "execFile",
    "execFileSync",
    "fork",
    "execa",
    "execaSync",
];
const WRITERS: [&str; 2] = ["writeFile", "writeFileSync"];
const CONFIG_FLAGS: [&str; 3] = ["--tsconfig", "-p", "--project"];
const SPACE: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";

static RESOLUTION_HINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"node_modules|NODE_PATH|typeRoots|preserve-symlinks|(?-u:\b)paths{SPACE}*:|['"`]paths['"`]"#
    ))
    .expect("pattern")
});
static CONFIG_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"tsconfig[0-9A-Za-z_.-]*\.json").expect("pattern"));
static READDIR: LazyLock<Regex> = LazyLock::new(|| Regex::new("^readdir").expect("pattern"));

fn is_readdir(scopes: &Scopes, node: Option<Node>) -> bool {
    let value = resolve_from(scopes, node, 0);
    let call = value.and_then(|value| {
        if value.is("AwaitExpression") {
            value.node("argument")
        } else {
            Some(value)
        }
    });
    call.is_some_and(|call| READDIR.is_match(&name_of_call(call)))
}

fn loop_call_owner<'v>(scopes: &Scopes<'_, 'v>, call: Option<Node<'v>>, program: Node<'v>) -> Option<Node<'v>> {
    let call = call.filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let looped = LOOPS.contains(&name_of_call(call).as_str()) && is_readdir(scopes, callee.node("object"));
    looped.then(|| scope_of(call, program))
}

/// `loopOwner`: the scope of a loop over a folder listing (`for...of` or `.forEach`/`.map`) around the call.
fn loop_owner<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, program: Node<'v>) -> Option<Node<'v>> {
    let callback = enclosing_function(node);
    for current in node.ancestors() {
        if Some(current) == callback {
            return loop_call_owner(scopes, current.parent(), program);
        }
        if current.is("ForOfStatement") {
            return is_readdir(scopes, current.node("right")).then(|| scope_of(node, program));
        }
    }
    None
}

fn mentions_config_file(node: Node) -> bool {
    std::iter::once(node).chain(node.subtree()).any(|part| {
        part.is("Literal")
            && matches!(part.get("value"), Value::Text(..))
            && part.text("value").is_some_and(|text| CONFIG_FILE.is_match(&text))
    })
}

fn spawns_in_stage(scopes: &Scopes, call: Node, argument: Node) -> bool {
    let Some(value) = resolve_from(scopes, Some(argument), 0) else {
        return false;
    };
    if value.is("ObjectExpression") {
        let cwd = property_named(value, "cwd").and_then(|property| property.node("value"));
        return cwd.is_some_and(|cwd| in_temp(scopes, cwd)) && runs_resolving_tool(scopes, call);
    }
    if !value.is("ArrayExpression") {
        return false;
    }
    let elements = value.list("elements");
    elements.iter().enumerate().any(|(index, element)| {
        let flag = resolve_from(scopes, *element, 0);
        let is_flag = flag.is_some_and(|flag| {
            flag.is("Literal")
                && matches!(flag.get("value"), Value::Text(..))
                && flag
                    .text("value")
                    .is_some_and(|text| CONFIG_FLAGS.contains(&text.as_ref()))
        });
        is_flag
            && elements
                .get(index + 1)
                .copied()
                .flatten()
                .is_some_and(|following| in_temp(scopes, following))
    })
}

fn uses_stage(scopes: &Scopes, call: Node) -> bool {
    let name = name_of_call(call);
    let arguments = call.nodes("arguments");
    if WRITERS.contains(&name.as_str()) {
        let target = call.list("arguments").first().copied().flatten();
        return target.is_some_and(|target| in_temp(scopes, target) && mentions_config_file(target));
    }
    SPAWNERS.contains(&name.as_str())
        && arguments
            .iter()
            .any(|argument| spawns_in_stage(scopes, call, *argument))
}

fn scope_name(scope: Node) -> Option<String> {
    if scope.is("FunctionDeclaration") {
        return scope.node("id").and_then(|id| id.name()).map(Cow::into_owned);
    }
    let declarator = scope.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator
        .node("id")
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name())
        .map(Cow::into_owned)
}

/// Where the first token starts: ESLint's Program range leaves out the hashbang and the comments before it.
fn first_token(text: &str, comments: &[Comment]) -> usize {
    let mut at = hashbang(text).map_or(0, |line| line.end);
    loop {
        at = text[at..]
            .find(|character: char| !is_space(character))
            .map_or(text.len(), |offset| at + offset);
        match comments.iter().find(|comment| comment.span.start as usize == at) {
            Some(comment) => at = comment.span.end as usize,
            None => return at,
        }
    }
}

fn has_resolution_hint(scopes: &Scopes, (text, comments): (&str, &[Comment]), scope: Node) -> bool {
    let slice = |node: Node| &text[node.start() as usize..node.end() as usize];
    let own = if scope.is("Program") {
        &text[first_token(text, comments).min(scope.end() as usize)..scope.end() as usize]
    } else {
        slice(scope)
    };
    if RESOLUTION_HINT.is_match(own) {
        return true;
    }
    let Some(symbol) = scope_name(scope).and_then(|name| scopes.variable_by_name(&name, scope.start())) else {
        return false;
    };
    scopes
        .references(symbol)
        .iter()
        .any(|reference| RESOLUTION_HINT.is_match(enclosing_function(reference.identifier).map_or(text, slice)))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let program = view.program();
    let mut links: Vec<(Node, Node)> = Vec::new();
    let mut uses: HashSet<u32> = HashSet::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let target = call.list("arguments").get(1).copied().flatten();
        let linked =
            LINKERS.contains(&name_of_call(call).as_str()) && target.is_some_and(|target| in_temp(scopes, target));
        if linked
            && let Some(owner) = loop_owner(scopes, call, program)
            && !links.iter().any(|(scope, _)| *scope == owner)
        {
            links.push((owner, call));
        }
        if uses_stage(scopes, call) {
            uses.insert(scope_of(call, program).index);
        }
    }
    let text = context.file.text;
    let found: Vec<(u32, u32)> = links
        .into_iter()
        .filter(|(scope, _)| {
            uses.contains(&scope.index) && !has_resolution_hint(scopes, (text, &context.file.program.comments), *scope)
        })
        .map(|(_, link)| (link.start(), link.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
