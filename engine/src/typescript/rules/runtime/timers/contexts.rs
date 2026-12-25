use crate::typescript::rules::runtime::lifecycles::close::is_close_name;
use crate::typescript::rules::runtime::lifecycles::scopes::{
    all_nodes, callee_property, calls_in, hook_callback_of, is_function,
};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const EFFECT_HOOKS: &[&str] = &["useEffect", "useLayoutEffect", "useInsertionEffect"];
const STATE_HOOKS: &[&str] = &["useState", "useReducer"];
const UNMOUNT_NAMES: &[&str] = &["disconnectedCallback", "ngOnDestroy", "componentWillUnmount"];
const GLOBAL_OWNERS: &[&str] = &["window", "globalThis", "global", "self"];
const ABORTERS: &[&str] = &["abort", "destroy", "close", "kill"];
const LIVENESS: &[&str] = &["mounted", "unmounted", "disposed", "destroyed", "closed", "alive"];

/// The callback of a `setTimeout` statement whose handle is dropped.
pub fn discarded_timeout(call: Node) -> Option<Node> {
    let callee = call.node("callee")?;
    let global = if callee.is("Identifier") {
        name_of(Some(callee)).as_deref() == Some("setTimeout")
    } else {
        callee.is("MemberExpression")
            && !callee.flag("computed")
            && GLOBAL_OWNERS.contains(&name_of(callee.node("object")).unwrap_or_default().as_str())
            && name_of(callee.node("property")).as_deref() == Some("setTimeout")
    };
    let statement = call.parent().is_some_and(|parent| parent.is("ExpressionStatement"));
    if global && statement {
        call.nodes("arguments").first().copied()
    } else {
        None
    }
}

pub fn promise_executor(call: Node) -> Option<Node> {
    let function = call.ancestors().find(|ancestor| is_function(*ancestor))?;
    let parent = function.parent().filter(|parent| parent.is("NewExpression"))?;
    (name_of(parent.node("callee")).as_deref() == Some("Promise")
        && parent.nodes("arguments").first() == Some(&function))
    .then_some(function)
}

fn calls_any<'v>(root: Node<'v>, names: &[String]) -> Vec<Node<'v>> {
    calls_in(root)
        .into_iter()
        .filter(|call| {
            call.node("callee")
                .filter(|callee| callee.is("Identifier"))
                .and_then(|callee| name_of(Some(callee)))
                .is_some_and(|name| names.contains(&name))
        })
        .collect()
}

fn timer_aborts(callback: Node, reject_name: &str) -> bool {
    if callback.is("Identifier") {
        return name_of(Some(callback)).as_deref() == Some(reject_name);
    }
    is_function(callback)
        && calls_in(callback).into_iter().any(|call| {
            let name = callee_property(call);
            let aborter = name.as_deref().is_some_and(|name| ABORTERS.contains(&name));
            let identifier = call.node("callee").is_some_and(|callee| callee.is("Identifier"));
            aborter || (identifier && name.as_deref() == Some(reject_name))
        })
}

pub fn abandons_promise_timer(executor: Node, callback: Node) -> bool {
    let params = executor.nodes("params");
    let names: Vec<String> = params
        .iter()
        .filter(|param| param.is("Identifier"))
        .filter_map(|param| name_of(Some(*param)))
        .collect();
    let Some(reject_name) = params.get(1).and_then(|param| name_of(Some(*param))) else {
        return false;
    };
    if !timer_aborts(callback, &reject_name) {
        return false;
    }
    let in_timer = if is_function(callback) {
        calls_any(callback, &names)
    } else {
        Vec::new()
    };
    calls_any(executor, &names).iter().any(|call| !in_timer.contains(call))
}

pub fn in_effect_callback(call: Node, boundary: Node) -> bool {
    for ancestor in call.ancestors() {
        if ancestor == boundary {
            return false;
        }
        if is_function(ancestor) && hook_callback_of(ancestor).is_some_and(|hook| EFFECT_HOOKS.contains(&hook.as_str()))
        {
            return true;
        }
    }
    false
}

fn setter_of(node: Node) -> Option<String> {
    if !node.is("VariableDeclarator") {
        return None;
    }
    let id = node.node("id").filter(|id| id.is("ArrayPattern"))?;
    let init = node.node("init").filter(|init| init.is("CallExpression"))?;
    if !callee_property(init).is_some_and(|hook| STATE_HOOKS.contains(&hook.as_str())) {
        return None;
    }
    let setter = id.list("elements").get(1).copied().flatten()?;
    if setter.is("Identifier") {
        name_of(Some(setter))
    } else {
        None
    }
}

pub fn state_setters(component: Node) -> Vec<String> {
    component
        .node("body")
        .map(all_nodes)
        .unwrap_or_default()
        .into_iter()
        .filter_map(setter_of)
        .collect()
}

/// `/^_?(is)?(mounted|unmounted|disposed|destroyed|closed|alive)$/iu`.
fn is_liveness_name(name: &str) -> bool {
    let name: String = name
        .chars()
        .map(|c| match c {
            '\u{17f}' => 's',
            '\u{212a}' => 'k',
            other => other.to_ascii_lowercase(),
        })
        .collect();
    let name = name.strip_prefix('_').unwrap_or(&name);
    let name = name.strip_prefix("is").unwrap_or(name);
    LIVENESS.contains(&name)
}

pub fn guards_liveness(callback: Node) -> bool {
    if !is_function(callback) {
        return false;
    }
    let Some(body) = callback.node("body") else {
        return false;
    };
    all_nodes(body)
        .into_iter()
        .filter(|node| node.is("IfStatement"))
        .filter_map(|node| node.node("test"))
        .any(|test| {
            all_nodes(test)
                .into_iter()
                .any(|node| name_of(Some(node)).is_some_and(|name| is_liveness_name(&name)))
        })
}

pub fn updates_component(callback: Node, setters: &[String]) -> bool {
    !calls_any(callback, setters).is_empty()
}

pub fn clears_timeouts(root: Node) -> bool {
    calls_in(root)
        .into_iter()
        .any(|call| callee_property(call).as_deref() == Some("clearTimeout"))
}

pub fn disposable_class(class_body: Node) -> bool {
    class_body.nodes("body").into_iter().any(|member| {
        let name = if member.is("MethodDefinition") {
            name_of(member.node("key"))
        } else {
            None
        };
        name.is_some_and(|name| is_close_name(Some(&name)) || UNMOUNT_NAMES.contains(&name.as_str()))
    })
}

pub fn uses_this(callback: Node) -> bool {
    all_nodes(callback).into_iter().any(|node| node.is("ThisExpression"))
}
