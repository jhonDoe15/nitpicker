//! The built-in functions of Python and Go whose results are sizes, positions and absolute values.
use super::Scope;
use crate::conditions::node::{Node, Tree};
use crate::conditions::unit::Language;
use crate::typescript::rules::logic_terms::ValueModel;

const GO_TEXT_SEARCHES: [&str; 9] = [
    "Index",
    "LastIndex",
    "IndexByte",
    "LastIndexByte",
    "IndexRune",
    "IndexFunc",
    "LastIndexFunc",
    "IndexAny",
    "LastIndexAny",
];

fn is_go_search(callee: &Node) -> bool {
    let owner = callee.children.first().filter(|_| callee.is("member"));
    let Some(owner) = owner.filter(|owner| owner.is_name("free")) else {
        return false;
    };
    match owner.value.as_deref() {
        Some("strings" | "bytes") => callee.value_in(&GO_TEXT_SEARCHES),
        Some("slices") => callee.value_in(&["Index", "IndexFunc"]),
        _ => false,
    }
}

fn is_python_search(callee: &Node, scope: &Scope) -> bool {
    let receiver = callee.children.first().filter(|_| callee.is("member"));
    let kind = receiver
        .filter(|receiver| receiver.is("name"))
        .and_then(|receiver| scope.type_of(receiver));
    callee.value_in(&["find", "rfind"]) && kind.is_some_and(|kind| &**kind == "str")
}

fn named(call: &Node, language: Language) -> Option<ValueModel> {
    let callee = call.first();
    if !callee.is_name("free") || call.children.len() != 2 {
        return None;
    }
    let name = callee.text.as_deref().or(callee.value.as_deref())?;
    match (language, name) {
        (_, "len") | (Language::Go, "cap") => Some(ValueModel::Size),
        (Language::Python, "abs") => Some(ValueModel::Absolute),
        _ => None,
    }
}

pub fn builtin_model(call: &Tree, scope: &Scope) -> Option<ValueModel> {
    let callee = call.first();
    let is_search = match scope.language {
        Language::Go => is_go_search(callee),
        _ => is_python_search(callee, scope),
    };
    if is_search {
        return Some(ValueModel::Index);
    }
    named(call, scope.language)
}
