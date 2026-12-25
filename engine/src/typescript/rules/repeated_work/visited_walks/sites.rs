//! `walk-sites.mts`: the functions that run for every node of a tree, the recursive functions of a file, and the
//! walk over the code of a function that leaves nested functions closed.
use crate::typescript::rules::support::nodes::{is_function, is_identifier, unwrap};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const WALK_CALLS: &[&str] = &[
    "forEach",
    "forEachChild",
    "map",
    "traverse",
    "visitEachChild",
    "visitNodes",
    "walk",
];
const VISITOR_CALLS: &[&str] = &[
    "ancestor",
    "full",
    "fullAncestor",
    "recursive",
    "simple",
    "traverse",
    "walk",
];
const WRAPPERS: &[&str] = &[
    "ChainExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
];

static VISITOR_METHOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:visit|enter|exit|preVisit|postVisit|endVisit|leave)(?:[A-Z_$]|$)").expect("pattern")
});
static VISITOR_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Visitor|Scanner|Walker|BaseListener|TreeListener").expect("pattern"));

pub struct Visited<'v> {
    pub function: Node<'v>,
    pub param: String,
}

fn is_name_slot(node: Node, child: Node) -> bool {
    let plain = !node.flag("computed");
    (plain && node.is("MemberExpression") && node.node("property") == Some(child))
        || (plain && node.is("Property") && !node.flag("shorthand") && node.node("key") == Some(child))
}

/// `nodesUnder`: the node and the code under it, parents first; nested functions are listed but not entered unless
/// `into_functions`.
pub fn nodes_under(root: Node, into_functions: bool) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(current) = pending.pop() {
        found.push(current);
        if current == root || into_functions || !is_function(current) {
            let children: Vec<Node> = current
                .children()
                .into_iter()
                .filter(|child| !is_name_slot(current, *child))
                .collect();
            pending.extend(children.into_iter().rev());
        }
    }
    found
}

/// `stripped`: the value under optional chains, `as`, `!`, `satisfies` and `<T>` assertions.
pub fn stripped(node: Node) -> Node {
    unwrap(node, WRAPPERS)
}
fn root_of(node: Node) -> Node {
    let mut current = stripped(node);
    loop {
        let next = if current.is("MemberExpression") {
            current.node("object")
        } else if current.is("CallExpression") {
            current
                .node("callee")
                .filter(|callee| callee.is("MemberExpression"))
                .and_then(|callee| callee.node("object"))
        } else {
            None
        };
        match next {
            Some(next) => current = stripped(next),
            None => return current,
        }
    }
}

fn is_part(node: Node, first: &str) -> bool {
    let plain = stripped(node);
    !plain.is("Identifier") && is_identifier(Some(root_of(plain)), first)
}

fn is_part_or_whole(node: Node, first: &str) -> bool {
    is_identifier(Some(stripped(node)), first) || is_part(node, first)
}

fn declared_name(node: Node) -> Option<String> {
    if node.is("Identifier") {
        return node.name().map(|name| name.into_owned());
    }
    let declarator = node
        .list("declarations")
        .first()
        .copied()
        .flatten()
        .filter(|_| node.is("VariableDeclaration"))?;
    declarator
        .node("id")
        .filter(|id| id.is("Identifier"))?
        .name()
        .map(|name| name.into_owned())
}

fn child_names(nodes: &[Node], first: &str) -> Vec<String> {
    let mut names = Vec::new();
    for node in nodes {
        if node.is("ForOfStatement") && node.node("right").is_some_and(|right| is_part_or_whole(right, first)) {
            names.extend(node.node("left").and_then(declared_name));
        } else if node.is("VariableDeclarator")
            && node.node("id").is_some_and(|id| id.is("Identifier"))
            && node.node("init").is_some_and(|init| is_part(init, first))
        {
            names.extend(node.node("id").and_then(|id| id.name()).map(|name| name.into_owned()));
        } else if is_function(*node) {
            let Some(call) = node
                .parent()
                .filter(|call| call.is("CallExpression") && call.list("arguments").contains(&Some(*node)))
            else {
                continue;
            };
            let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
            if callee
                .and_then(|callee| callee.node("object"))
                .is_some_and(|object| is_part_or_whole(object, first))
            {
                names.extend(
                    node.nodes("params")
                        .into_iter()
                        .filter(|param| param.is("Identifier"))
                        .filter_map(|param| param.name().map(|name| name.into_owned())),
                );
            }
        }
    }
    names
}

fn property_identifier(member: Node) -> Option<String> {
    if !member.is("MemberExpression") || member.flag("computed") {
        return None;
    }
    member
        .node("property")
        .filter(|property| property.is("Identifier"))?
        .name()
        .map(|name| name.into_owned())
}

/// `calleeName`: the name a call is made by, plain or as a member.
pub fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    property_identifier(callee)
}

fn class_start(node: Node) -> Option<u32> {
    node.ancestors()
        .find(|ancestor| ancestor.is("ClassDeclaration") || ancestor.is("ClassExpression"))
        .map(|class| class.start())
}

fn class_key(node: Node) -> String {
    class_start(node).map_or_else(|| "undefined".to_string(), |start| start.to_string())
}

/// `shownName`: the name without the class it is keyed by.
pub fn shown_name(name: &str) -> &str {
    name.split('@').next().unwrap_or(name)
}

/// `calledName`: a plain name, or `this.<name>@<class>` for a method of the same class.
pub fn called_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    if !callee.node("object").is_some_and(|object| object.is("ThisExpression")) {
        return None;
    }
    property_identifier(callee).map(|name| format!("this.{name}@{}", class_key(call)))
}

fn method_name(function: Node) -> Option<String> {
    let holder = function.parent()?;
    if !holder.is("MethodDefinition")
        || holder.text("kind").as_deref() != Some("method")
        || holder.node("value") != Some(function)
        || holder.flag("computed")
    {
        return None;
    }
    holder
        .node("key")
        .filter(|key| key.is("Identifier"))?
        .name()
        .map(|name| name.into_owned())
}

pub fn function_name(function: Node) -> Option<String> {
    if function.is("FunctionDeclaration") {
        return function.node("id")?.name().map(|name| name.into_owned());
    }
    if let Some(method) = method_name(function) {
        return Some(format!("this.{method}@{}", class_key(function)));
    }
    let holder = function.parent()?;
    if !holder.is("VariableDeclarator") || holder.node("init") != Some(function) {
        return None;
    }
    holder
        .node("id")
        .filter(|id| id.is("Identifier"))?
        .name()
        .map(|name| name.into_owned())
}

pub fn param_names(function: Node) -> Option<Vec<String>> {
    function
        .list("params")
        .into_iter()
        .map(|param| {
            param
                .filter(|param| param.is("Identifier"))?
                .name()
                .map(|name| name.into_owned())
        })
        .collect()
}

fn passes_itself(call: Node, name: &str, first: &str) -> bool {
    let arguments = call.list("arguments");
    let head = arguments.first().copied().flatten();
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    WALK_CALLS.contains(&callee_name(call).unwrap_or_default().as_str())
        && arguments.iter().any(|argument| is_identifier(*argument, name))
        && (head.is_some_and(|head| is_identifier(Some(stripped(head)), first))
            || callee
                .and_then(|callee| callee.node("object"))
                .is_some_and(|object| is_part_or_whole(object, first)))
}

pub fn is_recursive(function: Node, name: &str, params: &[String]) -> bool {
    let (Some(first), Some(body)) = (params.first(), function.node("body")) else {
        return false;
    };
    let nodes = nodes_under(body, true);
    let children = child_names(&nodes, first);
    nodes.iter().any(|node| {
        if !node.is("CallExpression") {
            return false;
        }
        let plain = node.list("arguments").first().copied().flatten().map(stripped);
        let into_child = plain.is_some_and(|plain| {
            is_part(plain, first)
                || (plain.is("Identifier")
                    && plain
                        .name()
                        .is_some_and(|child| children.iter().any(|known| *known == child)))
        });
        (called_name(*node).as_deref() == Some(name) && into_child) || passes_itself(*node, name, first)
    })
}

fn property_name(property: Node) -> Option<String> {
    if property.flag("computed") {
        return None;
    }
    property
        .node("key")
        .filter(|key| key.is("Identifier"))?
        .name()
        .map(|name| name.into_owned())
}

fn returning_function(object: Node) -> Option<Node> {
    let holder = object.parent()?;
    if holder.is("ArrowFunctionExpression") && holder.node("body") == Some(object) {
        return Some(holder);
    }
    if !holder.is("ReturnStatement") {
        return None;
    }
    holder.ancestors().find(|ancestor| is_function(*ancestor))
}

fn is_visitor_object(object: Node) -> bool {
    let Some(holder) = object.parent() else { return false };
    if holder.is("CallExpression")
        && holder.list("arguments").contains(&Some(object))
        && VISITOR_CALLS.contains(&callee_name(holder).unwrap_or_default().as_str())
    {
        return true;
    }
    let Some(creator) = returning_function(object).and_then(|function| function.parent()) else {
        return false;
    };
    (creator.is("Property") && property_name(creator).as_deref() == Some("create"))
        || (creator.is("MethodDefinition") && !creator.flag("computed") && is_identifier(creator.node("key"), "create"))
}

fn type_name(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Identifier") {
        return node.name().map(|name| name.into_owned());
    }
    property_identifier(node)
}

fn is_visitor_class_method(function: Node) -> bool {
    let Some(method) = method_name(function) else {
        return false;
    };
    let Some(owner) = function
        .parent()
        .and_then(|holder| holder.parent())
        .and_then(|body| body.parent())
    else {
        return false;
    };
    if !VISITOR_METHOD.is_match(&method) || !(owner.is("ClassDeclaration") || owner.is("ClassExpression")) {
        return false;
    }
    let mut types = vec![owner.node("superClass")];
    types.extend(
        owner
            .nodes("implements")
            .into_iter()
            .map(|clause| clause.node("expression")),
    );
    types
        .into_iter()
        .any(|kind| VISITOR_TYPE.is_match(&type_name(kind).unwrap_or_default()))
}

fn is_visitor_method(function: Node) -> bool {
    if is_visitor_class_method(function) {
        return true;
    }
    let Some(property) = function.parent() else {
        return false;
    };
    property.is("Property")
        && property.node("value") == Some(function)
        && property_name(property).is_some()
        && property
            .parent()
            .is_some_and(|object| object.is("ObjectExpression") && is_visitor_object(object))
}

/// `visitedFunctions`: the functions with a plain first parameter that run for every node of a tree.
pub fn visited_functions<'v>(functions: &[Node<'v>]) -> Vec<Visited<'v>> {
    functions
        .iter()
        .filter_map(|function| {
            let params = param_names(*function)?;
            let param = params.first()?.clone();
            let name = function_name(*function);
            let visited =
                is_visitor_method(*function) || name.is_some_and(|name| is_recursive(*function, &name, &params));
            visited.then_some(Visited {
                function: *function,
                param,
            })
        })
        .collect()
}
