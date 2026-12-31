//! Marks the calls and members whose values are known to be sizes, positions, absolute or random numbers, or to stay
//! the same between two reads.
use super::Scope;
use super::builtins::builtin_model;
use super::types::{Kind, kind_of, without_generics};
use crate::conditions::node::{Node, Text, Tree, literal, rebuilt, written};
use crate::conditions::unit::Language;
use crate::typescript::rules::logic_terms::ValueModel;
use std::sync::Arc;

const INDEX_SEARCHES: [&str; 4] = ["indexOf", "lastIndexOf", "indexOfFirst", "indexOfLast"];
const STRING_READS: [&str; 8] = [
    "length",
    "isEmpty",
    "isBlank",
    "trim",
    "strip",
    "toLowerCase",
    "toUpperCase",
    "hashCode",
];

fn is_kotlin(scope: &Scope) -> bool {
    scope.language == Language::Kotlin
}

fn receiver_kind(receiver: Option<&Tree>, scope: &Scope) -> Option<Kind> {
    let receiver = receiver.filter(|receiver| receiver.is("name"))?;
    let of = scope.type_of(receiver)?;
    Some(kind_of(of, scope.resolver.as_ref()))
}

fn size_of(call: &Node, receiver: &Tree, kind: Kind, scope: &Scope) -> Node {
    let name = if kind == Kind::String { "length" } else { "size" };
    let member = Node {
        kind: "member",
        value: Some(name.into()),
        ..call.with(vec![receiver.clone()])
    };
    if is_kotlin(scope) {
        return Node {
            model: Some(ValueModel::Size),
            ..member
        };
    }
    Node {
        kind: "call",
        model: Some(ValueModel::Size),
        ..call.with(vec![Arc::new(Node { text: None, ..member })])
    }
}

/// `x.isEmpty()` as `x.size() == 0`.
fn emptiness(call: &Node, scope: &Scope) -> Option<Node> {
    let callee = call.first();
    let receiver = callee.children.first().filter(|_| callee.is("member"));
    let kind = receiver_kind(receiver, scope).filter(|kind| kind.is_searchable())?;
    let operator = match callee.value.as_deref()? {
        "isEmpty" => "==",
        "isNotEmpty" => "!=",
        _ => return None,
    };
    if call.children.len() != 1 {
        return None;
    }
    let size = size_of(call, receiver?, kind, scope);
    Some(Node {
        kind: "binary",
        value: Some(operator.into()),
        ..call.with(vec![Arc::new(size), Arc::new(literal("number", "0"))])
    })
}

fn is_float(argument: &Tree, scope: &Scope) -> bool {
    if argument.is("literal") {
        let value = written(argument.value.as_ref());
        return argument.literal == Some("number") && value.contains(['.', 'e', 'E', 'd', 'D', 'f', 'F']);
    }
    receiver_kind(Some(argument), scope) == Some(Kind::Float)
}

pub fn is_math(callee: &Node) -> bool {
    let owner = callee.children.first().filter(|_| callee.is("member"));
    owner.is_some_and(|owner| owner.is("name") && owner.value_in(&["Math", "StrictMath"]))
}

fn model_of_function(call: &Node, scope: &Scope) -> Option<ValueModel> {
    let callee = call.first();
    let arguments = &call.children[1..];
    if callee.value_is("abs") && arguments.len() == 1 && is_float(&arguments[0], scope) {
        let is_kotlin_abs = is_kotlin(scope)
            && match callee.text.as_deref() {
                Some("kotlin.math.abs") => true,
                Some("abs") => callee.is("name"),
                _ => false,
            };
        if is_math(callee) || is_kotlin_abs {
            return Some(ValueModel::Absolute);
        }
    }
    (callee.value_is("random") && arguments.is_empty() && is_math(callee)).then_some(ValueModel::Random)
}

fn reads_of(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::String => &STRING_READS,
        Kind::Optional => &["isPresent", "isEmpty"],
        Kind::List | Kind::Collection => &["size", "isEmpty"],
        _ => &[],
    }
}

fn model_of_method(call: &Node, scope: &Scope) -> Option<ValueModel> {
    let callee = call.first();
    let kind = receiver_kind(callee.children.first().filter(|_| callee.is("member")), scope)?;
    let is_plain = call.children.len() == 1;
    let is_size =
        (callee.value_is("size") && kind.is_collection()) || (callee.value_is("length") && kind == Kind::String);
    if is_plain && is_size {
        return Some(ValueModel::Size);
    }
    if kind.is_searchable() && callee.value_in(&INDEX_SEARCHES) {
        return Some(ValueModel::Index);
    }
    (is_plain && callee.value_in(reads_of(kind))).then_some(ValueModel::Stable)
}

fn getter_key(callee: &Node, scope: &Scope) -> Option<Text> {
    if callee.is("name") {
        let value = callee
            .value
            .as_ref()
            .expect("condition tree: a called name has a value");
        return Some(value.strip_suffix("()").map_or_else(|| value.clone(), Text::from));
    }
    let owner = callee.children.first().filter(|_| callee.is("member"))?;
    let of = if owner.is("this") {
        scope.owner?
    } else {
        scope.type_of(owner)?
    };
    Some(format!("{}#{}", without_generics(of), written(callee.value.as_ref())).into())
}

fn model_of_getter(call: &Node, scope: &Scope) -> Option<ValueModel> {
    let getters = scope.getters.filter(|_| call.children.len() == 1)?;
    getters
        .contains(&getter_key(call.first(), scope)?)
        .then_some(ValueModel::Stable)
}

/// Kotlin's `items.count()` is its size.
fn counted(call: &Node, scope: &Scope) -> Option<Node> {
    let callee = call.first();
    if !is_kotlin(scope) || !callee.value_is("count") || call.children.len() != 1 || !callee.is("member") {
        return None;
    }
    let receiver = callee.children.first();
    let kind = receiver_kind(receiver, scope).filter(|kind| *kind == Kind::Array || kind.is_collection())?;
    Some(size_of(call, receiver?, kind, scope))
}

fn call(call: Node, scope: &Scope) -> Tree {
    let call = Arc::new(call);
    let model = if matches!(scope.language, Language::Python | Language::Go) {
        builtin_model(&call, scope)
    } else {
        if let Some(read) = counted(&call, scope).or_else(|| emptiness(&call, scope)) {
            return Arc::new(read);
        }
        model_of_function(&call, scope)
            .or_else(|| model_of_method(&call, scope))
            .or_else(|| model_of_getter(&call, scope))
    };
    with_model(call, model)
}

fn with_model(node: Tree, model: Option<ValueModel>) -> Tree {
    match model {
        Some(_) => Arc::new(Node {
            model,
            ..Node::clone(&node)
        }),
        None => node,
    }
}

fn member(member: Node, scope: &Scope) -> Tree {
    let kind = receiver_kind(member.children.first(), scope);
    let is_size = match member.value.as_deref() {
        Some("size") => kind.is_some_and(|kind| kind == Kind::Array || kind.is_collection()),
        Some("length") => matches!(kind, Some(Kind::Array | Kind::String)),
        _ => false,
    };
    with_model(Arc::new(member), is_size.then_some(ValueModel::Size))
}

fn plain(callee: &Tree) -> Tree {
    match callee.model {
        Some(_) => Arc::new(Node {
            model: None,
            ..Node::clone(callee)
        }),
        None => callee.clone(),
    }
}

pub fn modelled(tree: &Tree, scope: &Scope) -> Tree {
    rebuilt(tree, &mut |node, mut children| match node.kind {
        "call" => {
            let callee = children.first_mut().expect("condition tree: a call has a callee");
            *callee = plain(callee);
            call(node.with(children), scope)
        }
        "member" => member(node.with(children), scope),
        _ => Arc::new(node.with(children)),
    })
}
