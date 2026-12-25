//! `createFactCollector` of the refs rule: bindings, call edges, places a ref may be passed on, JSX `ref` targets and
//! every `.current` access, each inside a function.
use super::super::{enclosing_function, is_identifier, is_type_expression};
use crate::typescript::rules::react_x::unwrap;
use crate::typescript::rules::support::view::{Node, View};

pub enum Binding<'v> {
    Identifier {
        id: Node<'v>,
        position: i64,
        value: Node<'v>,
    },
    Member {
        object: Node<'v>,
        property: String,
        position: i64,
        value: Node<'v>,
    },
    Function {
        id: Node<'v>,
        node: Node<'v>,
    },
}

pub struct Access<'v> {
    pub node: Node<'v>,
    pub function: Node<'v>,
    pub initialization: bool,
    pub write: bool,
}

pub struct Site<'v> {
    pub caller: Node<'v>,
    pub node: Node<'v>,
}

#[derive(Default)]
pub struct Facts<'v> {
    pub bindings: Vec<Binding<'v>>,
    pub calls: Vec<Site<'v>>,
    pub passes: Vec<Site<'v>>,
    pub jsx_refs: Vec<Node<'v>>,
    pub accesses: Vec<Access<'v>>,
}

fn parent_past_types(node: Node) -> Option<Node> {
    let mut parent = node.parent();
    while let Some(wrapper) = parent.filter(|parent| is_type_expression(*parent)) {
        parent = wrapper.parent();
    }
    parent
}

fn is_or_wraps(slot: Option<Node>, node: Node) -> bool {
    slot.is_some_and(|slot| slot == node || unwrap(slot) == node)
}

/// The write a parent makes to `node`: the target of `=`, `++` or `delete`.
fn written_by(parent: Node, node: Node) -> bool {
    match parent.kind() {
        "AssignmentExpression" => is_or_wraps(parent.node("left"), node),
        "UpdateExpression" => is_or_wraps(parent.node("argument"), node),
        "UnaryExpression" if parent.text("operator").as_deref() == Some("delete") => {
            is_or_wraps(parent.node("argument"), node)
        }
        _ => false,
    }
}

/// `isNestedRefCurrentWrite`: `ref.current.inner = value`.
fn nested_write(node: Node) -> bool {
    let mut outer = node;
    let mut nested = false;
    loop {
        let Some(parent) = parent_past_types(outer) else {
            return false;
        };
        if parent.is("MemberExpression") && is_or_wraps(parent.node("object"), outer) {
            outer = parent;
            nested = true;
            continue;
        }
        return nested && written_by(parent, outer);
    }
}

/// `isPatternWriteTarget`: `({ a: ref.current } = value)`, `for (ref.current of items)`.
fn pattern_write(node: Node) -> bool {
    let mut child = node;
    while let Some(current) = child.parent() {
        match current.kind() {
            "MemberExpression" if !is_or_wraps(current.node("object"), child) => return false,
            "Property" if current.node("value") != Some(child) => return false,
            "MemberExpression" | "Property" | "ObjectPattern" | "ArrayPattern" | "RestElement" => {}
            "AssignmentPattern" if current.node("left") != Some(child) => return false,
            "AssignmentPattern" => {}
            "AssignmentExpression" => {
                return current.text("operator").as_deref() == Some("=") && current.node("left") == Some(child);
            }
            "ForInStatement" | "ForOfStatement" => return current.node("left") == Some(child),
            _ => return false,
        }
        child = current;
    }
    false
}

/// `getRefAccess`.
fn access<'v>(node: Node<'v>, function: Node<'v>) -> Access<'v> {
    let parent = parent_past_types(node);
    let direct = parent.is_some_and(|parent| written_by(parent, node));
    let initialization = parent.is_some_and(|parent| {
        parent.is("AssignmentExpression")
            && parent.text("operator").as_deref() == Some("=")
            && is_or_wraps(parent.node("left"), node)
    });
    Access {
        node,
        function,
        initialization,
        write: direct || nested_write(node) || pattern_write(node),
    }
}

fn position(node: Node) -> i64 {
    i64::from(node.start())
}

pub fn collect(view: &View) -> Facts<'_> {
    let mut facts = Facts::default();
    for node in view.nodes() {
        match node.kind() {
            "AssignmentExpression" if node.text("operator").as_deref() == Some("=") => {
                let (Some(left), Some(value)) = (node.node("left").map(unwrap), node.node("right")) else {
                    continue;
                };
                if is_identifier(left, None) {
                    facts.bindings.push(Binding::Identifier {
                        id: left,
                        position: position(node),
                        value,
                    });
                    continue;
                }
                let property = left
                    .node("property")
                    .filter(|property| left.is("MemberExpression") && is_identifier(*property, None));
                let object = left
                    .node("object")
                    .map(unwrap)
                    .filter(|object| is_identifier(*object, None));
                if let (Some(property), Some(object)) = (property.and_then(|property| property.name()), object) {
                    facts.bindings.push(Binding::Member {
                        object,
                        property: property.into_owned(),
                        position: position(node),
                        value,
                    });
                }
            }
            "CallExpression" | "NewExpression" | "TaggedTemplateExpression" => {
                let Some(caller) = enclosing_function(node) else {
                    continue;
                };
                if node.is("CallExpression") {
                    facts.calls.push(Site { caller, node });
                }
                facts.passes.push(Site { caller, node });
            }
            "FunctionDeclaration" => {
                if let Some(id) = node.node("id") {
                    facts.bindings.push(Binding::Function { id, node });
                }
            }
            "JSXAttribute" => {
                let named = node
                    .node("name")
                    .is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("ref"));
                let value = node
                    .node("value")
                    .filter(|value| named && value.is("JSXExpressionContainer"));
                if let Some(expression) = value
                    .and_then(|value| value.node("expression"))
                    .map(unwrap)
                    .filter(|expression| is_identifier(*expression, None))
                {
                    facts.jsx_refs.push(expression);
                }
            }
            "MemberExpression" => {
                if node
                    .node("property")
                    .is_some_and(|property| is_identifier(property, Some("current")))
                {
                    if let Some(function) = enclosing_function(node) {
                        facts.accesses.push(access(node, function));
                    }
                }
            }
            "VariableDeclarator" => {
                let id = node.node("id").filter(|id| is_identifier(*id, None));
                if let (Some(id), Some(value)) = (id, node.node("init")) {
                    facts.bindings.push(Binding::Identifier {
                        id,
                        position: position(node),
                        value,
                    });
                }
            }
            _ => {}
        }
    }
    facts
}
