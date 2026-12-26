//! A listing returned by a function of the same file, as in `listNames(dir)`: the directory is the argument given
//! for the parameter that the function lists.
use super::is_empty_array;
use crate::typescript::rules::path_joins::Scope;
use crate::typescript::rules::path_joins::references::write_count;
use crate::typescript::rules::runtime::races::entries::returned_values;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::resolve_function;

fn is_written(scope: &Scope, name: Node) -> bool {
    variable_of(scope.scopes, name).is_none_or(|variable| write_count(scope.scopes, variable) > 0)
}

fn parameter_index(scope: &Scope, helper: Node, directory: Option<Node>) -> Option<usize> {
    let directory = directory.filter(|directory| directory.is("Identifier") && !is_written(scope, *directory))?;
    let declared = scope.scopes.defs(variable_of(scope.scopes, directory)?).first()?.name;
    let parameters = helper.list("params");
    if parameters
        .first()
        .copied()
        .flatten()
        .and_then(|first| first.name())
        .as_deref()
        == Some("this")
    {
        return None;
    }
    parameters.into_iter().position(|parameter| parameter == Some(declared))
}

pub fn helper_directory<'s>(
    scope: &Scope<'_, '_, 's>,
    call: Node<'s>,
    directory_of: impl Fn(Node<'s>) -> Option<Node<'s>>,
) -> Option<Node<'s>> {
    let callee = call.node("callee")?;
    let helper = resolve_function(scope.scopes, Some(callee)).filter(|helper| !helper.flag("generator"))?;
    if helper.is("FunctionDeclaration") && is_written(scope, callee) {
        return None;
    }
    let mut listed = returned_values(helper)
        .into_iter()
        .filter(|value| !is_empty_array(Some(*value)));
    let index = parameter_index(scope, helper, directory_of(listed.next()?))?;
    if listed.any(|value| parameter_index(scope, helper, directory_of(value)) != Some(index)) {
        return None;
    }
    let given: Vec<Node> = call.nodes("arguments").into_iter().take(index + 1).collect();
    if given.iter().any(|argument| argument.is("SpreadElement")) {
        None
    } else {
        given.get(index).copied()
    }
}
