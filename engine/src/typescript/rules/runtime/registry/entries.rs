use crate::typescript::rules::runtime::globals::is_built_in;
use crate::typescript::rules::runtime::lifecycles::scopes::{
    all_nodes, callee_property, calls_in, is_function, source_of,
};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const COMPARISONS: &[&str] = &["===", "!==", "==", "!="];

pub struct Registration<'v> {
    pub owner: Node<'v>,
    pub map: String,
    pub key: String,
    pub value: String,
}

fn receiver_of(call: Node) -> Option<Node> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") && !callee.flag("computed") {
        callee.node("object")
    } else {
        None
    }
}

fn root_name(node: Node) -> Option<String> {
    let mut current = node;
    while current.is("MemberExpression") {
        current = current.node("object")?;
    }
    if current.is("Identifier") {
        name_of(Some(current))
    } else {
        None
    }
}

fn is_parameter_of(owner: Node, name: Option<&str>) -> bool {
    owner.nodes("params").into_iter().any(|param| {
        let target = if param.is("AssignmentPattern") {
            param.node("left")
        } else {
            Some(param)
        };
        target
            .is_some_and(|target| target.is("Identifier") && name_of(Some(target)).as_deref() == name && name.is_some())
    })
}

fn implicit_arguments(owner: Node) -> bool {
    std::iter::once(owner)
        .chain(owner.ancestors())
        .any(|node| is_function(node) && !node.is("ArrowFunctionExpression"))
}

fn shared_map(scopes: &Scopes<'_, '_>, map: Node, owner: Node) -> bool {
    let root = root_name(map);
    if map.is("MemberExpression") {
        return root.is_none() && map.node("object").is_some_and(|object| object.is("ThisExpression"));
    }
    let name = root.unwrap_or_default();
    match scopes.variable_by_name(&name, owner.start()) {
        Some(variable) => scopes
            .defs(variable)
            .iter()
            .all(|definition| !owner.contains(definition.node)),
        None => (name == "arguments" && implicit_arguments(owner)) || is_built_in(&name),
    }
}

fn argument_is(source: &str, call: Node, text: &str) -> bool {
    call.nodes("arguments")
        .first()
        .is_some_and(|first| source_of(source, *first) == text)
}

fn owner_set<'v>(source: &str, calls: &[Node<'v>], owner: Node, del: Node, key_text: &str) -> Option<Node<'v>> {
    calls.iter().copied().find(|call| {
        callee_property(*call).as_deref() == Some("set")
            && call.nodes("arguments").len() == 2
            && call.end() <= del.start()
            && argument_is(source, *call, key_text)
            && !call.ancestors().any(|ancestor| {
                is_function(ancestor) && ancestor != owner && owner.contains(ancestor) && ancestor.contains(del)
            })
    })
}

fn rejects_duplicates(source: &str, calls: &[Node], owner: Node, set: Option<Node>, key_text: &str) -> bool {
    calls_in(owner)
        .into_iter()
        .any(|call| callee_property(call).as_deref() == Some("clearTimeout"))
        || calls.iter().any(|call| {
            let name = callee_property(*call);
            let reads = name.as_deref() == Some("has")
                || (name.as_deref() == Some("get") && set.is_some_and(|set| call.end() <= set.start()));
            reads && argument_is(source, *call, key_text)
        })
}

fn registration_in<'v>(
    scopes: &Scopes<'_, 'v>,
    source: &str,
    owner: Node<'v>,
    del: Node<'v>,
) -> Option<Registration<'v>> {
    let map = receiver_of(del)?;
    let key = *del.nodes("arguments").first()?;
    if !shared_map(scopes, map, owner) {
        return None;
    }
    let (map_text, key_text) = (source_of(source, map), source_of(source, key));
    let calls: Vec<Node> = calls_in(owner)
        .into_iter()
        .filter(|call| receiver_of(*call).is_some_and(|receiver| source_of(source, receiver) == map_text))
        .collect();
    let set = owner_set(source, &calls, owner, del, key_text);
    let value = set
        .and_then(|set| set.nodes("arguments").get(1).copied())
        .filter(|value| value.is("Identifier"))?;
    let own_key = key.is("Literal") || is_parameter_of(owner, root_name(key).as_deref());
    let value_text = source_of(source, value);
    (own_key && !rejects_duplicates(source, &calls, owner, set, key_text) && value_text != key_text).then(|| {
        Registration {
            owner,
            map: map_text.to_string(),
            key: key_text.to_string(),
            value: name_of(Some(value)).unwrap_or_default(),
        }
    })
}

pub fn later_registration<'v>(
    scopes: &Scopes<'_, 'v>,
    source: &str,
    del: Node<'v>,
    teardown: Node<'v>,
) -> Option<Registration<'v>> {
    teardown
        .ancestors()
        .filter(|owner| is_function(*owner))
        .find_map(|owner| registration_in(scopes, source, owner, del))
}

fn is_plain_name(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn reads_entry(text: &str, entry: &str, value: &str) -> bool {
    text == entry
        || text.strip_prefix(entry).is_some_and(|rest| rest.starts_with("?."))
        || (is_plain_name(text) && text != value && text != "undefined")
}

fn aliases_of(owner: Node, value: &str) -> Vec<String> {
    let mut names = vec![value.to_string()];
    for node in all_nodes(owner) {
        if !node.is("VariableDeclarator") {
            continue;
        }
        let id = node.node("id").filter(|id| id.is("Identifier"));
        let init = node
            .node("init")
            .filter(|init| init.is("Identifier") && name_of(Some(*init)).as_deref() == Some(value));
        names.extend(id.zip(init).and_then(|(id, _)| name_of(Some(id))));
    }
    names
}

pub fn compares_entry(source: &str, teardown: Node, registration: &Registration) -> bool {
    let entry = format!("{}.get({})", registration.map, registration.key);
    let names = aliases_of(registration.owner, &registration.value);
    all_nodes(teardown).into_iter().any(|node| {
        if !node.is("BinaryExpression")
            || !node
                .text("operator")
                .is_some_and(|operator| COMPARISONS.contains(&operator.as_ref()))
        {
            return false;
        }
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
            return false;
        };
        let (left, right) = (source_of(source, left), source_of(source, right));
        (names.iter().any(|name| name == left) && reads_entry(right, &entry, left))
            || (names.iter().any(|name| name == right) && reads_entry(left, &entry, right))
    })
}
