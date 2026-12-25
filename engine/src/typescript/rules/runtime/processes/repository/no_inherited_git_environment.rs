//! `no-inherited-git-environment`: git run in another folder with the caller's `GIT_` variables, which make it act on
//! the caller's repository instead.
use super::git_cleaning::{cleans_environment, cleans_process};
use super::git_command::of_list;
use crate::git_commands::{GitCommand, Verdict, is_git, of_line};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::child_heaps::child_calls::static_text;
use crate::typescript::rules::runtime::processes::bindings::{subprocess_bindings, with_promisified};
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-inherited-git-environment";
const NODE_FILE_FORMS: [&str; 4] = ["spawn", "spawnSync", "execFile", "execFileSync"];
const NODE_SHELL_FORMS: [&str; 2] = ["exec", "execSync"];
const EXECA_FILE_FORMS: [&str; 2] = ["execa", "execaSync"];
const EXECA_SHELL_FORMS: [&str; 2] = ["execaCommand", "execaCommandSync"];
const MESSAGE: &str = "This runs git in another folder with the inherited environment. Under a git hook, or in any shell that sets GIT_DIR or GIT_INDEX_FILE, git ignores the folder and writes to that repository instead. Pass an env without git's variables, for example the environment with every name that starts with GIT_ removed.";

static TEST_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|/)(__tests__|test|test-support|tests|e2e|testing)/|\.(test|spec|e2e)\.[cm]?[jt]sx?$")
        .expect("regex")
});
static TEMPORARY_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(mkdtemp(Sync)?|tmpdir|temporaryDirectory|tempy|getTempDir|tmp-promise)\b").expect("regex")
});
struct Run<'v> {
    command: GitCommand,
    options: Option<Node<'v>>,
    execa: bool,
}

fn run<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Option<Run<'v>> {
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten();
    let execa = EXECA_FILE_FORMS.contains(&method) || EXECA_SHELL_FORMS.contains(&method);
    if NODE_SHELL_FORMS.contains(&method) || EXECA_SHELL_FORMS.contains(&method) {
        let command = of_line(&line_of(env, argument(0))?)?;
        return Some(Run {
            command,
            options: argument(1),
            execa,
        });
    }
    let file_form = NODE_FILE_FORMS.contains(&method) || EXECA_FILE_FORMS.contains(&method);
    if !file_form || !static_text(env, argument(0)).is_some_and(|program| is_git(&program)) {
        return None;
    }
    let second = env.resolve_constant(argument(1));
    let listless = second.is_some_and(|second| second.is("ObjectExpression"));
    let command = of_list(env, argument(1).filter(|_| !listless));
    Some(Run {
        command,
        options: argument(if listless { 1 } else { 2 }),
        execa,
    })
}

/// The command line a shell form runs, with an unknown word for each value a template places in it.
fn line_of<'v>(env: Env<'_, '_, 'v>, command: Option<Node<'v>>) -> Option<String> {
    let value = env.resolve_constant(command)?;
    if !value.is("TemplateLiteral") {
        return static_text(env, Some(value));
    }
    let quasis = value.nodes("quasis");
    let cooked = quasis.into_iter().map(|quasi| match quasi.get("value") {
        crate::typescript::rules::support::view::Value::Node(index) => value
            .view
            .at(index)
            .text("cooked")
            .map(|text| text.into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    });
    Some(cooked.collect::<Vec<_>>().join(" ? "))
}

fn property<'v>(object: Node<'v>, name: &str) -> Option<Node<'v>> {
    object.nodes("properties").into_iter().find(|property| {
        property.is("Property")
            && property
                .node("key")
                .and_then(|key| key.name().or_else(|| key.text("value")))
                .as_deref()
                == Some(name)
    })
}

pub fn is_process_member(node: Node, member: &str) -> bool {
    node.is("MemberExpression")
        && node.node("object").and_then(|object| object.name()).as_deref() == Some("process")
        && node.node("property").and_then(|property| property.name()).as_deref() == Some(member)
}

fn is_current_folder(node: Node) -> bool {
    let call = node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| is_process_member(callee, "cwd"));
    let here = node.is("Literal") && node.text("value").as_deref() == Some(".");
    call || here || is_undefined(node)
}

fn is_undefined(node: Node) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some("undefined")
}

/// Whether the `env` option still carries the caller's variables: execa adds them unless told not to, Node only when
/// the object spreads them.
fn inherits<'v>(env: Env<'_, '_, 'v>, options: Node<'v>, execa: bool) -> bool {
    let extends = execa
        && property(options, "extendEnv")
            .and_then(|extend| extend.node("value"))
            .is_none_or(|value| value.get("value") != crate::typescript::rules::support::view::Value::Bool(false));
    let value = property(options, "env").and_then(|entry| env.resolve_constant(entry.node("value")));
    let Some(environment) = value else { return true };
    if is_process_member(environment, "env") || is_undefined(environment) {
        return true;
    }
    environment.is("ObjectExpression")
        && (extends
            || environment.nodes("properties").into_iter().any(|entry| {
                entry.is("SpreadElement")
                    && entry
                        .node("argument")
                        .is_some_and(|spread| is_process_member(spread, "env"))
            }))
}

/// Whether the call moves git to another folder and leaves it the caller's environment.
fn moves_with_inherited_environment<'v>(env: Env<'_, '_, 'v>, run: &Run<'v>) -> bool {
    let Some(options) = env.resolve_constant(run.options) else {
        return run.command.moved && run.options.is_none();
    };
    if options.is("ArrowFunctionExpression") || options.is("FunctionExpression") {
        return run.command.moved;
    }
    if !options.is("ObjectExpression")
        || options
            .nodes("properties")
            .iter()
            .any(|entry| entry.is("SpreadElement"))
    {
        return false;
    }
    let folder = property(options, "cwd").and_then(|cwd| env.resolve_constant(cwd.node("value")));
    let moved = run.command.moved || folder.is_some_and(|folder| !is_current_folder(folder));
    moved && inherits(env, options, run.execa)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    if !source.contains("git") {
        return;
    }
    let temporary = TEMPORARY_FOLDER.is_match(source);
    if !TEST_CODE.is_match(context.display()) {
        return;
    }
    let env = Env { scopes, source };
    let bindings = subprocess_bindings(view.program());
    let bindings = with_promisified(view.program(), &bindings);
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(method) = call.node("callee").and_then(|callee| callee_method(callee, &bindings)) else {
            continue;
        };
        let Some(run) = run(env, call, &method) else { continue };
        let changes = match run.command.verdict {
            Verdict::Writes => true,
            Verdict::Unknown => temporary,
            Verdict::Reads => false,
        };
        let given = env
            .resolve_constant(run.options)
            .filter(|options| options.is("ObjectExpression"));
        let given = given
            .and_then(|options| property(options, "env"))
            .and_then(|entry| entry.node("value"));
        if changes && moves_with_inherited_environment(env, &run) && !cleans_environment(env, call, given) {
            found.push((call.start(), call.end()));
        }
    }
    if found.is_empty() || cleans_process(env, view.program()) {
        return;
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
