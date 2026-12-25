//! `react-no-direct-dom`: queries and changes of the page DOM made from a file that renders.
use crate::typescript::rules::Context;
use crate::typescript::rules::react::names::unwrapped;
use crate::typescript::rules::react::state::is_write;
use crate::typescript::rules::react::{name_of, references_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "react-no-direct-dom";
const MESSAGE: &str = "Do not query or change the page DOM directly: render the value from state or props, render \
    into another node with `createPortal`, and reach an element through a ref (`ref.current.style`, focus, \
    measuring); `document.documentElement` and `document.body` may change their class, style and attributes. An \
    exception fits only for a third-party widget or a file download.";
const QUERY_METHODS: [&str; 6] = [
    "getElementById",
    "getElementsByClassName",
    "getElementsByName",
    "getElementsByTagName",
    "querySelector",
    "querySelectorAll",
];
const CREATION_METHODS: [&str; 2] = ["createElement", "createElementNS"];
const CONTENT_PROPERTIES: [&str; 4] = ["innerHTML", "innerText", "outerHTML", "textContent"];
const CONTENT_METHODS: [&str; 4] = [
    "createContextualFragment",
    "insertAdjacentHTML",
    "insertAdjacentText",
    "setHTMLUnsafe",
];
const WRITE_METHODS: [&str; 2] = ["write", "writeln"];
const ATTRIBUTE_METHODS: [&str; 3] = ["setAttribute", "removeAttribute", "toggleAttribute"];
const STYLE_METHODS: [&str; 2] = ["setProperty", "removeProperty"];
const INSERTION_METHODS: [&str; 9] = [
    "after",
    "append",
    "appendChild",
    "before",
    "insertAdjacentElement",
    "insertBefore",
    "prepend",
    "replaceChildren",
    "replaceWith",
];
const CLASS_LIST_METHODS: [&str; 4] = ["add", "remove", "toggle", "replace"];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];
const PAGE_ELEMENTS: [&str; 3] = ["documentElement", "body", "head"];
const CHANGEABLE_PAGE_ELEMENTS: [&str; 2] = ["documentElement", "body"];
const ROOT_MOUNTS: [&str; 3] = ["createRoot", "hydrateRoot", "createPortal"];
const MAX_ALIASES: usize = 8;

static UI_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|/)(?:ui/|adapters/|shared/|lib/|use(?:[A-Z]|-)[^/]*$)").expect("pattern"));

fn one_of(set: &[&str], name: Option<&str>) -> bool {
    name.is_some_and(|name| set.contains(&name))
}

/// `propertyName`: the name of a plain `.name` member.
fn property_name(member: Node) -> Option<String> {
    if member.is("MemberExpression") && !member.flag("computed") {
        name_of(member.node("property"))
    } else {
        None
    }
}

fn definition_count(scopes: &Scopes, identifier: Node) -> Option<usize> {
    variable_of(scopes, identifier).map(|variable| scopes.defs(variable).len())
}

/// `isNeverReassigned` and the single `const`-like declaration of `constInitOf`: the initializer of the variable.
fn const_init_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    if !node.is("Identifier") {
        return None;
    }
    let variable = variable_of(scopes, node)?;
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declarator = Some(definition.node)
        .filter(|declarator| definition.kind == DefKind::Variable && declarator.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))?;
    let is_const = declarator
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    let stays = is_const
        || references_of(scopes, variable)
            .into_iter()
            .all(|reference| !is_write(&reference) || is_declared(reference.identifier));
    stays.then(|| declarator.node("init").map(unwrapped)).flatten()
}

/// A write by a declaration (`reference.init`): the name is bound by a variable declarator or a `for` head.
fn is_declared(identifier: Node) -> bool {
    let mut child = identifier;
    for ancestor in identifier.ancestors() {
        match ancestor.kind() {
            "VariableDeclarator" => return ancestor.node("id") == Some(child),
            "AssignmentPattern" if ancestor.node("left") != Some(child) => return false,
            "ArrayPattern" | "ObjectPattern" | "Property" | "RestElement" | "AssignmentPattern" => {}
            _ => return false,
        }
        child = ancestor;
    }
    false
}

fn alias_chain<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let mut chain = vec![unwrapped(node)];
    let mut at = 0;
    while let Some(current) = chain.get(at).copied() {
        at += 1;
        let following = if chain.len() < MAX_ALIASES + 1 {
            const_init_of(scopes, current)
        } else {
            None
        };
        chain.extend(following);
    }
    chain
}

fn alias_target<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Node<'s> {
    alias_chain(scopes, node).pop().unwrap_or(node)
}

fn is_global(scopes: &Scopes, node: Node, names: &[&str]) -> bool {
    let target = alias_target(scopes, node);
    target.is("Identifier")
        && one_of(names, name_of(Some(target)).as_deref())
        && definition_count(scopes, target).is_none_or(|count| count == 0)
}

fn is_document(scopes: &Scopes, node: Node) -> bool {
    let target = alias_target(scopes, node);
    if const_init_of(scopes, target).is_some() {
        return false;
    }
    if target.is("Identifier") {
        return is_global(scopes, target, &["document"]);
    }
    let name = property_name(target);
    name.as_deref() == Some("ownerDocument")
        || (name.as_deref() == Some("document")
            && target
                .node("object")
                .is_some_and(|object| is_global(scopes, object, &GLOBAL_OBJECTS)))
}

fn is_document_call(scopes: &Scopes, node: Node, methods: &[&str]) -> bool {
    let call = unwrapped(node);
    let Some(callee) = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    callee.node("object").is_some_and(|object| is_document(scopes, object))
        && one_of(methods, property_name(callee).as_deref())
}

fn page_element_name(scopes: &Scopes, node: Node) -> Option<String> {
    let target = unwrapped(node);
    let object = target.node("object").filter(|_| target.is("MemberExpression"))?;
    if is_document(scopes, object) {
        property_name(target)
    } else {
        None
    }
}

fn is_ref_element(scopes: &Scopes, node: Node) -> bool {
    let target = unwrapped(node);
    let alias = const_init_of(scopes, target);
    property_name(target).as_deref() == Some("current")
        || alias.is_some_and(|alias| property_name(alias).as_deref() == Some("current"))
}

fn is_page_node(scopes: &Scopes, node: Node) -> bool {
    alias_chain(scopes, node).into_iter().any(|target| {
        one_of(&PAGE_ELEMENTS, page_element_name(scopes, target).as_deref())
            || is_document_call(scopes, target, &QUERY_METHODS)
            || is_document_call(scopes, target, &CREATION_METHODS)
    })
}

/// An element handed in as a parameter (a ref callback's node, a transition callback's node, a floating-ui
/// `apply({ elements })`) or read from one, which the code does not query or build from the page.
fn is_owned_element(scopes: &Scopes, node: Node) -> bool {
    let mut root = alias_target(scopes, node);
    while root.is("MemberExpression") {
        let Some(object) = root.node("object") else {
            return false;
        };
        root = unwrapped(object);
    }
    let parameter = root.is("Identifier")
        && variable_of(scopes, root).is_some_and(|variable| {
            scopes
                .defs(variable)
                .iter()
                .all(|definition| definition.kind == DefKind::Parameter)
        })
        && definition_count(scopes, root).is_some_and(|count| count > 0);
    parameter && !is_page_node(scopes, node)
}

fn is_changeable(scopes: &Scopes, node: Node) -> bool {
    one_of(&CHANGEABLE_PAGE_ELEMENTS, page_element_name(scopes, node).as_deref())
        || is_ref_element(scopes, node)
        || is_owned_element(scopes, node)
}

fn is_outside_style(scopes: &Scopes, node: Node) -> bool {
    let target = unwrapped(node);
    property_name(target).as_deref() == Some("style")
        && target
            .node("object")
            .is_some_and(|object| !is_changeable(scopes, object))
}

fn is_style_assign(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrapped) else {
        return false;
    };
    let first = call.list("arguments").first().copied().flatten();
    let owner = callee.node("object").filter(|object| object.is("Identifier"));
    property_name(callee).as_deref() == Some("assign")
        && owner.is_some_and(|owner| name_of(Some(owner)).as_deref() == Some("Object"))
        && first.is_some_and(|first| is_outside_style(scopes, first))
}

fn is_class_list_change(scopes: &Scopes, name: &str, owner: Node) -> bool {
    let list = unwrapped(owner);
    CLASS_LIST_METHODS.contains(&name)
        && property_name(list).as_deref() == Some("classList")
        && list.node("object").is_some_and(|object| !is_changeable(scopes, object))
}

fn is_method_change(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"))
    else {
        return false;
    };
    let Some(name) = property_name(callee) else {
        return false;
    };
    let Some(owner) = callee.node("object") else {
        return false;
    };
    let name = name.as_str();
    CONTENT_METHODS.contains(&name)
        || (WRITE_METHODS.contains(&name) && is_document(scopes, owner))
        || is_style_assign(scopes, call)
        || is_class_list_change(scopes, name, owner)
        || (STYLE_METHODS.contains(&name) && is_outside_style(scopes, owner))
        || (ATTRIBUTE_METHODS.contains(&name) && is_page_node(scopes, owner) && !is_changeable(scopes, owner))
        || (INSERTION_METHODS.contains(&name) && is_page_node(scopes, owner) && !is_ref_element(scopes, owner))
}

fn is_dom_assignment(scopes: &Scopes, left: Node) -> bool {
    if !left.is("MemberExpression") {
        return false;
    }
    let name = property_name(left);
    if one_of(&CONTENT_PROPERTIES, name.as_deref()) {
        return true;
    }
    let Some(object) = left.node("object") else {
        return false;
    };
    if name.as_deref() == Some("className") {
        return !is_changeable(scopes, object);
    }
    is_outside_style(scopes, object)
}

fn is_root_mount(callee: Node) -> bool {
    let name = if callee.is("Identifier") {
        name_of(Some(callee))
    } else {
        property_name(callee)
    };
    one_of(&ROOT_MOUNTS, name.as_deref())
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut renders_jsx = UI_FILE.is_match(&context.file.path.replace('\\', "/"));
    let mut mounts_root = false;
    let (mut queries, mut changes) = (Vec::new(), Vec::new());
    for node in view.nodes() {
        match node.kind() {
            "JSXElement" => renders_jsx = true,
            "CallExpression" => {
                mounts_root = mounts_root || node.node("callee").is_some_and(is_root_mount);
                if is_document_call(scopes, node, &QUERY_METHODS) {
                    queries.push(node);
                }
                if is_method_change(scopes, node) {
                    changes.push(node);
                }
            }
            "AssignmentExpression" => {
                if node.node("left").is_some_and(|left| is_dom_assignment(scopes, left)) {
                    changes.push(node);
                }
            }
            _ => {}
        }
    }
    if !renders_jsx {
        return;
    }
    let found = if mounts_root {
        changes
    } else {
        [queries, changes].concat()
    };
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
