use super::classes::Classes;
use super::file::Read;
use super::receiver::{Bindings, Receiver, Verdict, judge};
use super::summary::text;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

fn mentioned(classes: &Classes, bindings: &Bindings, argument: Node) -> Vec<usize> {
    let body = argument.node("body").filter(|_| argument.is("ArrowFunctionExpression"));
    let value = body.unwrap_or(argument);
    let free = |it: Node| !bindings.variable(it);
    let name = match value.kind() {
        "Identifier" => Some(value).filter(|it| free(*it)).and_then(|it| it.text("name")),
        "MemberExpression" => {
            let space = value.node("object").filter(|it| it.is("Identifier") && free(*it));
            space
                .and_then(|_| value.node("property"))
                .and_then(|it| it.text("name"))
        }
        _ => None,
    };
    name.map_or_else(Vec::new, |name| classes.candidates(bindings.file, &name))
}

fn keys(source: Node) -> Vec<String> {
    let key = |property: Node| {
        if property.is("SpreadElement") {
            return property.node("argument").map_or_else(Vec::new, keys);
        }
        let name = property
            .node("key")
            .and_then(|it| it.text("name").or_else(|| it.text("value")));
        name.map(Cow::into_owned).into_iter().collect()
    };
    source.nodes("properties").into_iter().flat_map(key).collect()
}

fn named_keys(method: &str, sources: &[Node]) -> Vec<String> {
    let literal = |node: &Node| node.text("value").filter(|_| node.is("Literal")).map(Cow::into_owned);
    match method {
        "Object.assign" => sources.iter().flat_map(|it| keys(*it)).collect(),
        "Reflect.set" | "Object.defineProperty" => sources.first().and_then(literal).into_iter().collect(),
        _ => Vec::new(),
    }
}

pub fn handed(classes: &Classes, bindings: &Bindings, call: Node, read: &mut Read) {
    let arguments = call.nodes("arguments");
    for argument in &arguments {
        read.bound.extend(mentioned(classes, bindings, *argument));
    }
    let callee = call.node("callee");
    let method = callee.and_then(|it| Some(format!("{}.{}", text(it, "object")?, text(it, "property")?)));
    let writers = ["Object.assign", "Reflect.set", "Object.defineProperty"];
    let Some(method) = method.filter(|it| writers.contains(&it.as_str())) else {
        return;
    };
    let Some((target, sources)) = arguments.split_first() else {
        return;
    };
    match bindings.of_object(*target) {
        Receiver::This(class) | Receiver::Exact(class) | Receiver::Typed(class) => {
            read.reflected.insert(class);
        }
        Receiver::Plain => {}
        Receiver::Unknown if target.is("ObjectExpression") => {}
        Receiver::Unknown => {
            for name in named_keys(&method, sources) {
                for &owner in classes.holders.get(name.as_str()).into_iter().flatten() {
                    read.loose.entry((owner, name.clone())).or_default().written = true;
                }
            }
        }
    }
}

fn taken(node: Node<'_>) -> Option<(Node<'_>, Option<Node<'_>>)> {
    let (pattern, source) = match node.kind() {
        "VariableDeclarator" => (node.node("id"), node.node("init")),
        "AssignmentExpression" => (node.node("left"), node.node("right")),
        "Identifier" => (None, None),
        _ => (Some(node), None),
    };
    pattern
        .filter(|it| it.is("ObjectPattern"))
        .map(|pattern| (pattern, source))
}

pub fn destructured(classes: &Classes, bindings: &Bindings, node: Node, read: &mut Read) {
    let Some((pattern, source)) = taken(node) else { return };
    let receiver = match source {
        Some(source) => bindings.of_object(source),
        None if node.has("typeAnnotation") => bindings.annotated(node).unwrap_or(Receiver::Unknown),
        None => return,
    };
    for property in pattern.nodes("properties") {
        for (owner, name) in taken_fields(classes, &receiver, property) {
            read.loose.entry((owner, name)).or_default().shared = true;
        }
    }
}

/// The fields a property of an object pattern can take, each with its class.
fn taken_fields(classes: &Classes, receiver: &Receiver, property: Node) -> Vec<(usize, String)> {
    if property.is("RestElement") {
        return match receiver {
            Receiver::This(class) | Receiver::Exact(class) | Receiver::Typed(class) => {
                let fields = classes.list[*class].fields.iter();
                fields.map(|name| (*class, name.clone())).collect()
            }
            _ => Vec::new(),
        };
    }
    let Some(name) = text(property, "key") else {
        return Vec::new();
    };
    let holders = classes.holders.get(name.as_str()).into_iter().flatten();
    holders
        .filter(|owner| judge(classes, receiver, **owner) != Verdict::NotOurs)
        .map(|owner| (*owner, name.clone()))
        .collect()
}
