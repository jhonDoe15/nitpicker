//! `git-cleaning.mts`: whether the environment of one call, or of the whole process, loses git's variables.
use super::no_inherited_git_environment::is_process_member;
use crate::git_commands::{is_cleaning_name, names_git_variables};
use crate::typescript::rules::fan_out::resolve::{Env, name_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;

type IsEnvironment<'e, 'v> = &'e dyn Fn(Node<'v>) -> bool;

fn handles(env: Env, node: Node) -> bool {
    names_git_variables(&env.source[node.start() as usize..node.end() as usize])
}

fn drops_variable<'v>(env: Env<'_, '_, 'v>, target: Node<'v>, is_environment: IsEnvironment<'_, 'v>) -> bool {
    let object = target.node("object").filter(|_| target.is("MemberExpression"));
    if !object.is_some_and(is_environment) {
        return false;
    }
    if target.flag("computed") {
        names_variable(env, target.node("property"))
    } else {
        handles(env, target)
    }
}

/// `namesGitVariables`: a computed name, or a written one that is a git variable.
fn names_variable<'v>(env: Env<'_, '_, 'v>, name: Option<Node<'v>>) -> bool {
    env.resolve_constant(name)
        .is_some_and(|name| !name.is("Literal") || handles(env, name))
}

fn is_statement(call: Node) -> bool {
    let outer = call
        .parent()
        .filter(|parent| parent.is("AwaitExpression"))
        .unwrap_or(call);
    outer
        .parent()
        .is_some_and(|parent| matches!(parent.kind(), "ExpressionStatement" | "ArrowFunctionExpression"))
}

fn called_name(call: Node) -> String {
    let callee = call.node("callee");
    let member = callee.filter(|callee| callee.is("MemberExpression"));
    name_of(member.map_or(callee, |member| member.node("property"))).unwrap_or_default()
}

fn helper_handles<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    env.resolve_function(call.node("callee"))
        .is_some_and(|helper| handles(env, helper))
}

fn first_argument(call: Node) -> Option<Node> {
    call.list("arguments").first().copied().flatten()
}

fn call_cleans<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, is_environment: IsEnvironment<'_, 'v>) -> bool {
    if !first_argument(call).is_some_and(is_environment) {
        return false;
    }
    match called_name(call).as_str() {
        "assign" | "defineProperty" => handles(env, call),
        "deleteProperty" => true,
        _ => is_statement(call) && helper_handles(env, call),
    }
}

fn is_blank<'v>(env: Env<'_, '_, 'v>, value: Option<Node<'v>>) -> bool {
    env.resolve_constant(value).is_some_and(|value| match value.kind() {
        "Literal" => value.text("value").as_deref() == Some(""),
        "Identifier" => value.name().as_deref() == Some("undefined"),
        _ => false,
    })
}

fn assignment_cleans<'v>(
    env: Env<'_, '_, 'v>,
    target: Node<'v>,
    value: Option<Node<'v>>,
    is_environment: IsEnvironment<'_, 'v>,
) -> bool {
    if is_environment(target) {
        return value.is_some_and(|value| sets_git_variables(env, value));
    }
    drops_variable(env, target, is_environment) && (handles(env, target) || is_blank(env, value))
}

fn cleans<'v>(env: Env<'_, '_, 'v>, node: Node<'v>, is_environment: IsEnvironment<'_, 'v>) -> bool {
    match node.kind() {
        "UnaryExpression" => {
            let dropped = node
                .node("argument")
                .filter(|_| node.text("operator").as_deref() == Some("delete"));
            dropped.is_some_and(|target| drops_variable(env, target, is_environment))
        }
        "AssignmentExpression" => node
            .node("left")
            .is_some_and(|target| assignment_cleans(env, target, node.node("right"), is_environment)),
        "CallExpression" => call_cleans(env, node, is_environment),
        _ => false,
    }
}

/// `cleansProcess`: whether the file takes git's variables out of `process.env`, or calls a function named after it.
pub fn cleans_process<'v>(env: Env<'_, '_, 'v>, program: Node<'v>) -> bool {
    let handled = names_git_variables(env.source);
    let is_environment = |node: Node<'v>| {
        env.resolve_constant(Some(node))
            .is_some_and(|node| is_process_member(node, "env"))
    };
    program.view.nodes().any(|node| {
        if node.is("CallExpression") {
            let name = called_name(node);
            let named = is_statement(node) && is_cleaning_name(&name);
            if named || (handled && name == "stubEnv" && names_variable(env, first_argument(node))) {
                return true;
            }
        }
        let replaces = || node.is("AssignmentExpression") && node.node("left").is_some_and(is_environment);
        (handled || replaces()) && cleans(env, node, &is_environment)
    })
}

fn sets_git_variables<'v>(env: Env<'_, '_, 'v>, environment: Node<'v>) -> bool {
    let mut objects: Vec<Node> = env.resolve_constant(Some(environment)).into_iter().collect();
    let mut index = 0;
    while let Some(value) = objects.get(index).copied() {
        index += 1;
        if handles(env, value)
            || (value.is("CallExpression") && (is_cleaning_name(&called_name(value)) || helper_handles(env, value)))
        {
            return true;
        }
        if value.is("ObjectExpression") {
            let spreads = value
                .nodes("properties")
                .into_iter()
                .filter(|entry| entry.is("SpreadElement"));
            for spread in spreads.filter_map(|entry| env.resolve_constant(entry.node("argument"))) {
                if !objects.contains(&spread) {
                    objects.push(spread);
                }
            }
        }
    }
    false
}

fn is_cleaned_later<'v>(env: Env<'_, '_, 'v>, environment: Node<'v>) -> bool {
    let Some(variable) = variable_of(env.scopes, environment).filter(|_| environment.is("Identifier")) else {
        return false;
    };
    let uses: Vec<Node> = env
        .scopes
        .references(variable)
        .into_iter()
        .map(|reference| reference.identifier)
        .collect();
    uses.iter().any(|used| {
        let parent = used.parent();
        let member = parent.filter(|parent| parent.is("MemberExpression"));
        let holder = member.map_or(parent, |member| member.parent());
        holder.is_some_and(|holder| cleans(env, holder, &|node| uses.contains(&node)))
    })
}

/// `cleansEnvironment`: whether this call's own environment loses git's variables.
pub fn cleans_environment<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, environment: Option<Node<'v>>) -> bool {
    handles(env, call)
        || environment.is_some_and(|given| {
            sets_git_variables(env, given) || (names_git_variables(env.source) && is_cleaned_later(env, given))
        })
}
