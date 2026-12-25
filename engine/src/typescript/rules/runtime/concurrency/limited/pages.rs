//! `page-sizes.mts`: the rows of a query that asks for a written number of them.
use crate::typescript::rules::fan_out::resolve::{member_name, name_of, skipped, static_key};
use crate::typescript::rules::lookups::fixed::{Fixed, called_name, explicit_size};
use crate::typescript::rules::secrets::words::words_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};

const PAGE_KEYS: [&str; 2] = ["take", "limit"];
const ROWS: [&str; 7] = ["rows", "data", "items", "results", "records", "docs", "documents"];
const GROWS: [&str; 3] = ["flatMap", "flat", "concat"];
const NO_LIMIT: [&str; 3] = ["undefined", "Infinity", "MAX_SAFE_INTEGER"];

fn listed(name: Option<String>, names: &[&str]) -> bool {
    name.is_some_and(|name| names.contains(&name.as_str()))
}

fn is_count_of_rows(node: &Node) -> bool {
    node.is("CallExpression")
        && called_name(*node).is_some_and(|name| words_of(&name).iter().any(|word| word == "count"))
}

/// `growsWithRows`: a size read from the rows themselves, their `length` or a `count()` query, that nothing caps.
fn grows_with_rows(value: Node) -> bool {
    let capped = value.is("CallExpression") && called_name(value).as_deref() == Some("min");
    !capped && (!explicit_size(value) || value.descendants().iter().any(is_count_of_rows))
}

fn limits_rows<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let Some(value) = fixed.resolved_value(node).filter(|value| !grows_with_rows(*value)) else {
        return false;
    };
    if value.is("Literal") {
        return matches!(value.get("value"), Value::Number(number) if number > 0.0);
    }
    let name = match value.kind() {
        "MemberExpression" => member_name(value),
        "Identifier" => name_of(Some(value)),
        _ => None,
    };
    !listed(name, &NO_LIMIT) && !value.is("UnaryExpression")
}

fn page_option<'v>(fixed: &Fixed<'_, '_, '_, 'v>, argument: Node<'v>) -> bool {
    let options = fixed
        .resolved_value(Some(argument))
        .filter(|options| options.is("ObjectExpression"));
    let properties = options.map(|options| options.nodes("properties")).unwrap_or_default();
    properties.into_iter().any(|property| {
        property.is("Property")
            && listed(static_key(property), &PAGE_KEYS)
            && limits_rows(fixed, property.node("value"))
    })
}

fn as_call(node: Node) -> Option<Node> {
    let target = if matches!(node.kind(), "ChainExpression" | "TSNonNullExpression") {
        node.node("expression")?
    } else {
        node
    };
    Some(target).filter(|target| target.is("CallExpression"))
}

fn method_of(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(member_name)
}

fn is_page_call<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>) -> bool {
    let calls = std::iter::successors(as_call(skipped(node)), |call| {
        call.node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"))
            .and_then(as_call)
    });
    calls.take_while(|call| !listed(method_of(*call), &GROWS)).any(|call| {
        let arguments = call.nodes("arguments");
        let linked = listed(method_of(call), &PAGE_KEYS)
            && arguments.len() == 1
            && limits_rows(fixed, arguments.first().copied());
        linked || arguments.into_iter().any(|argument| page_option(fixed, argument))
    })
}

fn destructured_page<'v>(fixed: &Fixed<'_, '_, '_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let definition = fixed
        .env
        .first_def(identifier)
        .filter(|definition| definition.kind == DefKind::Variable)?;
    let id = definition.node.node("id")?;
    let first = id.is("ArrayPattern") && id.list("elements").first().copied().flatten() == Some(definition.name);
    let named = |property: Node| property.node("value") == Some(definition.name) && listed(static_key(property), &ROWS);
    let is_rows = first || (id.is("ObjectPattern") && id.nodes("properties").into_iter().any(named));
    definition.node.node("init").filter(|_| is_rows)
}

/// `isPageOfRows`.
pub fn is_page_of_rows<'v>(fixed: &Fixed<'_, '_, '_, 'v>, target: Node<'v>) -> bool {
    let page = match target.kind() {
        "Identifier" => destructured_page(fixed, target),
        "MemberExpression" if listed(member_name(target), &ROWS) => target.node("object"),
        _ => Some(target),
    };
    page.and_then(|page| fixed.resolved_value(Some(page)))
        .is_some_and(|page| is_page_call(fixed, page))
}
