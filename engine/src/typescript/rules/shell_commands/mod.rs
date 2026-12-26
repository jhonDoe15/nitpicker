//! `no-shell-string-command`: a `child_process` shell command built from a variable or template, a `shell` option
//! on a call that takes an argument list, and `sh -c <built command>` through such a call.
mod fixes;

use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::runtime::processes::bindings::is_promisify;
use crate::typescript::rules::security_values::{defs, resolve_constant, string_value};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::nodes::is_key;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::{
    ModuleBindings, imported_callee_name, module_bindings,
};
use fixes::{drop_shell_fix, exec_file_fix};

const RULE: &str = "no-shell-string-command";
const CHILD_PROCESS: &[&str] = &["child_process", "node:child_process"];
const SHELL_STRING_CALLS: [&str; 2] = ["exec", "execSync"];
const ARGUMENT_CALLS: [&str; 4] = ["spawn", "spawnSync", "execFile", "execFileSync"];
const SHELL_PROGRAMS: [&str; 8] = ["sh", "bash", "zsh", "dash", "ksh", "fish", "cmd", "cmd.exe"];
const SHELL_STRING: &str = "A shell command built from a variable or template is a command injection risk. Run the program with `execFile(program, [args])` or `spawn(program, [args])`, one argument per array entry. If the command is fixed and trusted, write it as a plain string literal.";
const SHELL_PROGRAM: &str = "`{{program}} {{flag}}` runs a command built from a variable or template through a shell, a command injection risk like `exec`. Run the program itself with `execFile(program, [args])`, one argument per array entry. If the command is fixed and trusted, write it as a plain string literal.";

/// `withPromisified`: top-level `const run = promisify(exec)` binds `run` as the function it wraps.
fn with_promisified(program: Node, mut bindings: ModuleBindings) -> ModuleBindings {
    let declarations = program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("VariableDeclaration"));
    let mut promisified = Vec::new();
    for declarator in declarations.flat_map(|declaration| declaration.nodes("declarations")) {
        let (Some(id), Some(init)) = (declarator.node("id"), declarator.node("init")) else {
            continue;
        };
        if !id.is("Identifier") || !init.is("CallExpression") {
            continue;
        }
        let wrapped = init.list("arguments").first().copied().flatten();
        let name = wrapped.and_then(|wrapped| imported_callee_name(wrapped, &bindings));
        if let (Some(name), Some(local)) = (name, id.name())
            && init.node("callee").is_some_and(is_promisify)
        {
            promisified.push((local.into_owned(), name));
        }
    }
    bindings.named.extend(promisified);
    bindings
}

fn is_plain_string(node: Node) -> bool {
    (node.is("Literal") && matches!(node.get("value"), Value::Text(..)))
        || (node.is("TemplateLiteral") && node.list("expressions").is_empty())
}

fn is_fixed_command(scopes: &Scopes, command: Node) -> bool {
    if is_plain_string(command) {
        return true;
    }
    let definitions = if command.is("Identifier") {
        defs(scopes, command)
    } else {
        Vec::new()
    };
    let Some(definition) = definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)
    else {
        return false;
    };
    let constant = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    constant && is_plain_string(definition.node.node("init").unwrap_or(command))
}

/// `keyText`: an identifier key's name, computed or not, or a literal key's value.
fn is_shell_key(key: Node) -> bool {
    is_key(key, "shell")
}

fn is_shell_property(property: Node) -> bool {
    let off = property
        .node("value")
        .is_some_and(|value| value.is("Literal") && value.get("value") == Value::Bool(false));
    property.is("Property") && property.node("key").is_some_and(is_shell_key) && !off
}

fn enables_shell(scopes: &Scopes, options: Node) -> bool {
    let mut pending = vec![options];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if pending[..index - 1].contains(&current) {
            continue;
        }
        let Some(object) = resolve_constant(scopes, Some(current)).filter(|object| object.is("ObjectExpression"))
        else {
            continue;
        };
        let properties = object.nodes("properties");
        if properties.iter().any(|property| is_shell_property(*property)) {
            return true;
        }
        pending.extend(
            properties
                .iter()
                .filter(|property| property.is("SpreadElement"))
                .filter_map(|spread| spread.node("argument")),
        );
    }
    false
}

fn is_command_flag(token: Option<&str>) -> bool {
    let Some(token) = token else { return false };
    if token == "/c" || token == "/C" {
        return true;
    }
    let letters = token.strip_prefix('-').unwrap_or("");
    !letters.is_empty() && letters.chars().all(|letter| letter.is_ascii_alphabetic()) && letters.contains('c')
}

struct ShellCommand<'v> {
    program: String,
    flag: String,
    command: Node<'v>,
}

fn shell_command<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<ShellCommand<'v>> {
    let arguments = call.list("arguments");
    let program = string_value(resolve_constant(scopes, arguments.first().copied().flatten()))?;
    let list =
        resolve_constant(scopes, arguments.get(1).copied().flatten()).filter(|list| list.is("ArrayExpression"))?;
    let last = program.split(['\\', '/']).next_back()?;
    if !SHELL_PROGRAMS.contains(&last) {
        return None;
    }
    let elements = list.list("elements");
    let flag_index = elements
        .iter()
        .position(|element| is_command_flag(string_value(*element).as_deref()))?;
    let command = elements
        .get(flag_index + 1)
        .copied()
        .flatten()
        .filter(|command| !command.is("SpreadElement"))?;
    let flag = string_value(elements[flag_index]).unwrap_or_default();
    Some(ShellCommand { program, flag, command })
}

/// What to say about a call, and what to offer.
fn finding(context: &Context, scopes: &Scopes, call: Node, bindings: &ModuleBindings) -> Option<(String, Fixes)> {
    let name = imported_callee_name(call.node("callee")?, bindings)?;
    let arguments = call.list("arguments");
    let command = arguments.first().copied().flatten();
    let shell_string = SHELL_STRING_CALLS.contains(&name.as_str())
        && command.is_some_and(|command| !is_fixed_command(scopes, command));
    let argument_call = ARGUMENT_CALLS.contains(&name.as_str());
    let shell_option = argument_call
        && arguments
            .iter()
            .skip(1)
            .flatten()
            .any(|options| enables_shell(scopes, *options));
    if shell_string {
        let edits = exec_file_fix(context, call, &name);
        return Some((SHELL_STRING.to_string(), Fixes::suggesting("useExecFile", edits)));
    }
    if shell_option {
        let edits = drop_shell_fix(context, call);
        return Some((SHELL_STRING.to_string(), Fixes::suggesting("dropShell", edits)));
    }
    let shell = if argument_call {
        shell_command(scopes, call)
    } else {
        None
    }?;
    let built = !is_fixed_command(scopes, shell.command);
    let text = || interpolate(SHELL_PROGRAM, &[("program", &shell.program), ("flag", &shell.flag)]);
    built.then(|| (text(), Fixes::default()))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let program = view.program();
    let bindings = with_promisified(program, module_bindings(program, CHILD_PROCESS));
    if bindings.is_empty() {
        return;
    }
    let found: Vec<(Node, (String, Fixes))> = view
        .nodes()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|call| finding(context, scopes, call, &bindings).map(|found| (call, found)))
        .collect();
    for (call, (message, fixes)) in found {
        context.report_fixing(RULE, (call.start(), Some(call.end())), message, &fixes);
    }
}
