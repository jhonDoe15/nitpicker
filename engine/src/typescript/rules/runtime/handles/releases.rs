use crate::typescript::rules::runtime::lifecycles::close::closers_of;
use crate::typescript::rules::runtime::lifecycles::owners::CloseScope;
use crate::typescript::rules::runtime::lifecycles::scopes::{all_nodes, calls_in, is_function, source_of};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const REMOVE_METHODS: &[&str] = &["off", "removeListener", "removeEventListener", "removeAllListeners"];
const OWNER_RELEASES: &[&str] = &["close", "destroy", "end", "terminate", "dispose", "disconnect", "stop"];
const CLEARERS: &[&str] = &["clearTimeout", "clearInterval"];

const SPACE: &str = r"[\t\n\x0b\x0c\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
static CAST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("{SPACE}+as{SPACE}+[A-Za-z0-9_]+")).expect("pattern"));

pub fn is_one_shot(call: Node) -> bool {
    let Some(options) = call
        .nodes("arguments")
        .get(2)
        .copied()
        .filter(|options| options.is("ObjectExpression"))
    else {
        return false;
    };
    options.nodes("properties").into_iter().any(|property| {
        if !property.is("Property") || property.flag("computed") {
            return false;
        }
        let name = name_of(property.node("key"));
        name.as_deref() == Some("signal")
            || (name.as_deref() == Some("once")
                && property
                    .node("value")
                    .is_some_and(|value| value.is("Literal") && value.get("value") == Value::Bool(true)))
    })
}

pub fn container_with_closers(node: Node) -> Option<CloseScope> {
    node.ancestors().find_map(|ancestor| {
        let closers = if ancestor.is("ClassBody") || is_function(ancestor) {
            closers_of(ancestor)
        } else {
            Vec::new()
        };
        (!closers.is_empty()).then_some(CloseScope {
            container: ancestor,
            closers,
        })
    })
}

pub fn runs_once(call: Node, owner: &CloseScope) -> bool {
    let Some(function) = call.ancestors().find(|ancestor| is_function(*ancestor)) else {
        return false;
    };
    let constructor = function
        .parent()
        .is_some_and(|parent| parent.is("MethodDefinition") && parent.text("kind").as_deref() == Some("constructor"));
    function == owner.container || constructor
}

pub fn normalized(source: &str, node: Node) -> String {
    let text = source_of(source, node);
    let mut kept = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '!' || characters.peek() == Some(&'=') {
            kept.push(character);
        }
    }
    let uncast = CAST.replace_all(&kept, "");
    let global = ["window.", "globalThis."]
        .iter()
        .find_map(|prefix| uncast.strip_prefix(prefix));
    global.unwrap_or(&uncast).to_string()
}

fn aliases_of(source: &str, container: Node, text: &str) -> Vec<String> {
    let mut names = vec![text.to_string()];
    for node in all_nodes(container) {
        let id = node
            .node("id")
            .filter(|id| node.is("VariableDeclarator") && id.is("Identifier"));
        let init = node.node("init").filter(|init| normalized(source, *init) == text);
        names.extend(id.zip(init).and_then(|(id, _)| name_of(Some(id))));
    }
    names
}

pub fn releases_listener(source: &str, container: Node, receiver: &str) -> bool {
    let names = aliases_of(source, container, receiver);
    calls_in(container).into_iter().any(|call| {
        let Some(callee) = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
        else {
            return false;
        };
        let method = name_of(callee.node("property")).unwrap_or_default();
        let object = callee.node("object").map(|object| normalized(source, object));
        object.is_some_and(|object| names.contains(&object))
            && (REMOVE_METHODS.contains(&method.as_str()) || OWNER_RELEASES.contains(&method.as_str()))
    })
}

pub fn clears_handle(source: &str, container: Node, handle: &str) -> bool {
    let names = aliases_of(source, container, handle);
    calls_in(container).into_iter().any(|call| {
        let Some(callee) = call.node("callee") else {
            return false;
        };
        let callee = if callee.is("MemberExpression") {
            callee.node("property")
        } else {
            Some(callee)
        };
        let argument = call.nodes("arguments").first().copied();
        callee.is_some_and(|callee| {
            callee.is("Identifier") && name_of(Some(callee)).is_some_and(|name| CLEARERS.contains(&name.as_str()))
        }) && argument.is_some_and(|argument| names.contains(&normalized(source, argument)))
    })
}

pub fn timer_handle(call: Node) -> Option<Node> {
    let parent = call.parent()?;
    if parent.is("AssignmentExpression") && parent.node("right") == Some(call) {
        return parent.node("left");
    }
    if parent.is("VariableDeclarator") && parent.node("init") == Some(call) {
        parent.node("id")
    } else {
        None
    }
}

pub fn inside_promise_executor(call: Node) -> bool {
    call.ancestors().any(|ancestor| {
        is_function(ancestor)
            && ancestor.parent().is_some_and(|parent| {
                parent.is("NewExpression") && name_of(parent.node("callee")).as_deref() == Some("Promise")
            })
    })
}
