use crate::typescript::rules::runtime::lifecycles::close::{function_name, is_close_name};
use crate::typescript::rules::runtime::lifecycles::scopes::{
    all_nodes, callee_property, calls_in, enclosing_method, source_of,
};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static STORE_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\b)(?:DisposableStore|CompositeDisposable|DisposableCollection)(?-u:\b)").expect("pattern")
});

const RELEASING: &[&str] = &["clear", "delete", "deleteAndLeak", "remove"];
const RELEASES: &[&str] = &["dispose", "clear", "off", "removeListener", "removeAllListeners"];

pub struct Registration<'v> {
    pub store: String,
    pub label: String,
    pub argument: Node<'v>,
}

fn this_field(node: Node) -> Option<String> {
    if node.is("MemberExpression") && node.node("object").is_some_and(|object| object.is("ThisExpression")) {
        name_of(node.node("property"))
    } else {
        None
    }
}

fn is_store_field(source: &str, class_body: Node, field: &str) -> bool {
    class_body.nodes("body").into_iter().any(|member| {
        member.is("PropertyDefinition")
            && name_of(member.node("key")).as_deref() == Some(field)
            && STORE_TYPE.is_match(source_of(source, member))
    })
}

fn created_in_call(argument: Node) -> bool {
    if argument.is("NewExpression") {
        return true;
    }
    argument.is("CallExpression")
        && callee_property(argument).is_some_and(|name| {
            name == "toDisposable"
                || name == "addDisposableListener"
                || name
                    .strip_prefix("on")
                    .and_then(|rest| rest.chars().next())
                    .is_some_and(|c| c.is_ascii_uppercase())
        })
}

pub fn registration_of<'v>(source: &str, call: Node<'v>, class_body: Node<'v>) -> Option<Registration<'v>> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let argument = *call
        .nodes("arguments")
        .first()
        .filter(|argument| created_in_call(**argument))?;
    if this_field(callee).as_deref() == Some("_register") {
        return Some(Registration {
            store: "this._register".to_string(),
            label: "this._register(...)".to_string(),
            argument,
        });
    }
    let field = this_field(callee.node("object")?)?;
    (name_of(callee.node("property")).as_deref() == Some("add") && is_store_field(source, class_body, &field)).then(
        || Registration {
            store: format!("this.{field}"),
            label: format!("this.{field}.add(...)"),
            argument,
        },
    )
}

fn mentions_field(root: Node, field: &str) -> bool {
    all_nodes(root)
        .into_iter()
        .any(|node| this_field(node).as_deref() == Some(field))
}

fn callee_object(call: Node) -> Option<Node> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"))
}

pub fn replaces_previous(call: Node, method: Node) -> bool {
    let assigned = call
        .parent()
        .filter(|parent| parent.is("AssignmentExpression") && parent.node("right") == Some(call));
    let Some(field) = assigned.and_then(|parent| this_field(parent.node("left")?)) else {
        return false;
    };
    let guarded = call.ancestors().any(|ancestor| {
        ancestor.is("IfStatement") && ancestor.node("test").is_some_and(|test| mentions_field(test, &field))
    });
    guarded
        || calls_in(method).into_iter().any(|other| {
            callee_property(other).is_some_and(|name| RELEASES.contains(&name.as_str()))
                && callee_object(other).is_some_and(|object| mentions_field(object, &field))
        })
}

fn store_texts(registration: &Registration) -> Vec<String> {
    vec![if registration.store == "this._register" {
        "this._store".to_string()
    } else {
        registration.store.clone()
    }]
}

fn releases_store(source: &str, call: Node, texts: &[String]) -> bool {
    callee_object(call).is_some_and(|object| texts.iter().any(|text| text == source_of(source, object)))
        && callee_property(call).is_some_and(|name| RELEASING.contains(&name.as_str()))
}

pub fn removes_itself(source: &str, registration: &Registration) -> bool {
    let texts = store_texts(registration);
    calls_in(registration.argument)
        .into_iter()
        .any(|call| releases_store(source, call, &texts))
}

pub fn clears_store(source: &str, registration: &Registration, class_body: Node) -> bool {
    let texts = store_texts(registration);
    calls_in(class_body).into_iter().any(|other| {
        let closing = enclosing_method(other).is_some_and(|method| is_close_name(function_name(method).as_deref()));
        releases_store(source, other, &texts)
            || (callee_property(other).as_deref() == Some("dispose")
                && !closing
                && callee_object(other)
                    .is_some_and(|object| texts.iter().any(|text| text == source_of(source, object))))
    })
}

pub fn is_lazy_init(method: Node) -> bool {
    let Some(body) = method.node("body") else { return false };
    let nodes = all_nodes(body);
    let assigned: Vec<String> = nodes
        .iter()
        .filter(|node| node.is("AssignmentExpression"))
        .filter_map(|node| this_field(node.node("left")?))
        .collect();
    let checked: Vec<String> = nodes
        .iter()
        .filter(|node| node.is("IfStatement"))
        .filter_map(|node| node.node("test"))
        .flat_map(all_nodes)
        .filter_map(this_field)
        .collect();
    assigned.iter().any(|field| checked.contains(field))
}
