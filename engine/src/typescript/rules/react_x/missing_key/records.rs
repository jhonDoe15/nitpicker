//! The preset's filter on `no-missing-key` (`list-records.mts`, `record-types.mts`): elements in arrays that hold a
//! record, such as a `[label, element]` pair or an array typed as a tuple, are no list items.
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

const LABEL_ITEMS: [&str; 5] = [
    "Literal",
    "TemplateLiteral",
    "CallExpression",
    "MemberExpression",
    "Identifier",
];
const APPENDING: [&str; 2] = ["push", "unshift"];
const ITERATORS: [&str; 2] = ["map", "flatMap"];
const ARRAY_TYPES: [&str; 2] = ["Array", "ReadonlyArray"];

fn chain<'v>(start: Node<'v>, next: impl Fn(Node<'v>) -> Option<Node<'v>>) -> Vec<Node<'v>> {
    let mut found = vec![start];
    let mut seen = vec![start];
    while let Some(step) = found.last().copied().and_then(&next) {
        if seen.contains(&step) {
            break;
        }
        seen.push(step);
        found.push(step);
    }
    found
}

fn branches(node: Node) -> Vec<Node> {
    match node.kind() {
        "ConditionalExpression" => [node.node("consequent"), node.node("alternate")]
            .into_iter()
            .flatten()
            .collect(),
        "LogicalExpression" => [node.node("left"), node.node("right")].into_iter().flatten().collect(),
        _ => Vec::new(),
    }
}

fn is_element_item(item: Option<Node>) -> bool {
    let mut pending: Vec<Node> = item.into_iter().collect();
    while let Some(next) = pending.pop() {
        if next.is("JSXElement") || next.is("JSXFragment") {
            return true;
        }
        pending.extend(branches(next));
    }
    false
}

fn is_branch_of(child: Node, parent: Node) -> bool {
    parent.is("LogicalExpression") || (parent.is("ConditionalExpression") && parent.node("test") != Some(child))
}

fn array_holding(element: Node) -> Option<Node> {
    let items = chain(element, |item| {
        item.parent().filter(|parent| is_branch_of(item, *parent))
    });
    items.last()?.parent().filter(|holder| holder.is("ArrayExpression"))
}

fn is_label(item: Option<Node>) -> bool {
    let Some(item) = item.filter(|item| LABEL_ITEMS.contains(&item.kind())) else {
        return false;
    };
    if item.is("Literal") {
        return !item.is_null_value();
    }
    !item.is("Identifier") || item.name().as_deref() != Some("undefined")
}

fn is_named_call(node: Option<Node>, names: &[&str]) -> bool {
    let Some(callee) = node
        .filter(|node| node.is("CallExpression"))
        .and_then(|node| node.node("callee"))
    else {
        return false;
    };
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("property").is_some_and(|property| {
            property.is("Identifier") && property.name().is_some_and(|name| names.contains(&name.as_ref()))
        })
}

/// `isJsxChild`.
fn is_jsx_child(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("JSXExpressionContainer") && !parent.parent().is_some_and(|holder| holder.is("JSXAttribute"))
    })
}

/// `callbackOf`: the function whose body is the array or returns it.
fn callback_of(array: Node) -> Option<Node> {
    let parent = array.parent()?;
    if parent.is("ArrowFunctionExpression") && parent.node("body") == Some(array) {
        return Some(parent);
    }
    let body = parent.parent().filter(|_| parent.is("ReturnStatement"))?;
    body.parent().filter(|_| body.is("BlockStatement"))
}

fn is_argument_of(node: Node, call: Node) -> bool {
    call.list("arguments").contains(&Some(node))
}

fn is_data_place(array: Node) -> bool {
    let Some(parent) = array.parent() else { return false };
    if parent.is("ArrayExpression") {
        return !is_jsx_child(parent);
    }
    if is_named_call(Some(parent), &APPENDING) {
        return true;
    }
    let Some(callback) = callback_of(array) else {
        return false;
    };
    let Some(call) = callback.parent() else { return false };
    is_named_call(Some(call), &ITERATORS)
        && call.list("arguments").first().copied().flatten() == Some(callback)
        && !is_jsx_child(call)
}

fn is_pair(array: Node) -> bool {
    let elements = array.list("elements");
    let [first, second] = elements[..] else { return false };
    ((is_label(first) && is_element_item(second)) || (is_element_item(first) && is_label(second)))
        && is_data_place(array)
}

fn program(node: Node) -> Option<Node> {
    node.ancestors().last()
}

fn declaration_named<'v>(program: Node<'v>, name: &str) -> Option<Node<'v>> {
    program.nodes("body").into_iter().find_map(|statement| {
        let declaration = if statement.is("ExportNamedDeclaration") {
            statement.node("declaration")?
        } else {
            statement
        };
        let typed = declaration.is("TSTypeAliasDeclaration") || declaration.is("TSInterfaceDeclaration");
        (typed && declaration.node("id").and_then(|id| id.name()).as_deref() == Some(name)).then_some(declaration)
    })
}

fn referenced_name(kind: Node) -> Option<String> {
    let name = kind
        .node("typeName")
        .filter(|name| kind.is("TSTypeReference") && name.is("Identifier"))?;
    name.name().map(|name| name.into_owned())
}

fn unwrapped<'v>(program: Node<'v>, kind: Node<'v>) -> Option<Node<'v>> {
    if kind.is("TSTypeOperator") {
        return kind.node("typeAnnotation");
    }
    let declaration = declaration_named(program, &referenced_name(kind)?)?;
    declaration
        .node("typeAnnotation")
        .filter(|_| declaration.is("TSTypeAliasDeclaration"))
}

/// `resolved`: the last step, a step met again included.
fn resolved<'v>(program: Node<'v>, kind: Node<'v>) -> Node<'v> {
    let start = unparenthesized_type(kind);
    let (mut current, mut seen) = (start, vec![start]);
    while let Some(next) = unwrapped(program, current).map(unparenthesized_type) {
        current = next;
        if seen.contains(&next) {
            break;
        }
        seen.push(next);
    }
    current
}

fn is_tuple_type(program: Node, kind: Option<Node>) -> bool {
    kind.is_some_and(|kind| resolved(program, kind).is("TSTupleType"))
}

fn is_tuple_list_type(program: Node, kind: Option<Node>) -> bool {
    let Some(kind) = kind else { return false };
    let list = resolved(program, kind);
    if list.is("TSArrayType") {
        return is_tuple_type(program, list.node("elementType"));
    }
    let arrays = referenced_name(list).is_some_and(|name| ARRAY_TYPES.contains(&name.as_str()));
    arrays
        && is_tuple_type(
            program,
            list.node("typeArguments")
                .and_then(|arguments| arguments.list("params").first().copied().flatten()),
        )
}

fn members_of<'v>(program: Node<'v>, kind: Node<'v>) -> Vec<Node<'v>> {
    let target = resolved(program, kind);
    if target.is("TSTypeLiteral") {
        return target.nodes("members");
    }
    let Some(declaration) = referenced_name(target).and_then(|name| declaration_named(program, &name)) else {
        return Vec::new();
    };
    if !declaration.is("TSInterfaceDeclaration") {
        return Vec::new();
    }
    declaration
        .node("body")
        .map(|body| body.nodes("body"))
        .unwrap_or_default()
}

fn key_name(key: Node, computed: bool) -> Option<String> {
    if key.is("Identifier") && !computed {
        return key.name().map(|name| name.into_owned());
    }
    let text = key.is("Literal") && matches!(key.get("value"), Value::Text(..));
    if text {
        key.text("value").map(|value| value.into_owned())
    } else {
        None
    }
}

fn annotation(node: Node) -> Option<Node> {
    node.node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
}

fn member_type<'v>(program: Node<'v>, kind: Option<Node<'v>>, key: Option<String>) -> Option<Node<'v>> {
    let (kind, key) = (kind?, key?);
    let member = members_of(program, kind).into_iter().find(|candidate| {
        candidate.is("TSPropertySignature")
            && candidate
                .node("key")
                .and_then(|name| key_name(name, candidate.flag("computed")))
                .as_deref()
                == Some(key.as_str())
    })?;
    annotation(member)
}

fn asserted_type(parent: Option<Node>) -> Option<Node> {
    parent
        .filter(|parent| parent.is("TSAsExpression") || parent.is("TSSatisfiesExpression"))
        .and_then(|parent| parent.node("typeAnnotation"))
}

fn declared_type(node: Node) -> Option<Node> {
    let parent = node.parent();
    if let Some(declarator) =
        parent.filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(node))
    {
        return declarator.node("id").and_then(annotation);
    }
    asserted_type(parent)
}

fn field_of<'v>(node: Node<'v>, holder: &str) -> Option<Node<'v>> {
    let parent = node
        .parent()
        .filter(|parent| parent.is("Property") && parent.node("value") == Some(node))?;
    parent.parent().filter(|outer| outer.is(holder)).map(|_| parent)
}

fn through_fields<'v>(program: Node<'v>, fields: &[Node<'v>], outer: Option<Node<'v>>) -> Option<Node<'v>> {
    fields.iter().rev().fold(outer, |kind, field| {
        member_type(
            program,
            kind,
            field.node("key").and_then(|key| key_name(key, field.flag("computed"))),
        )
    })
}

fn expected_type<'v>(program: Node<'v>, value: Node<'v>) -> Option<Node<'v>> {
    let holders = chain(value, |node| {
        if declared_type(node).is_some() {
            None
        } else {
            field_of(node, "ObjectExpression").and_then(|field| field.parent())
        }
    });
    let outermost = *holders.last()?;
    let fields: Vec<Node> = holders
        .iter()
        .filter_map(|node| field_of(*node, "ObjectExpression"))
        .collect();
    let kept = fields.len().min(holders.len() - 1);
    through_fields(program, &fields[..kept], declared_type(outermost))
}

fn annotation_of(binding: Node) -> Option<Node> {
    if binding.is("Identifier") || binding.is("ObjectPattern") {
        annotation(binding)
    } else {
        None
    }
}

fn enclosing_pattern(binding: Node) -> Option<Node> {
    let parent = binding.parent()?;
    if parent.is("AssignmentPattern") && parent.node("left") == Some(binding) {
        return Some(parent);
    }
    field_of(binding, "ObjectPattern").and_then(|field| field.parent())
}

fn binding_type<'v>(program: Node<'v>, binding: Node<'v>) -> Option<Node<'v>> {
    let steps = chain(binding, |node| {
        if annotation_of(node).is_some() {
            None
        } else {
            enclosing_pattern(node)
        }
    });
    let outermost = *steps.last()?;
    let fields: Vec<Node> = steps[..steps.len() - 1]
        .iter()
        .filter_map(|node| field_of(*node, "ObjectPattern"))
        .collect();
    through_fields(program, &fields, annotation_of(outermost))
}

fn is_const_assertion(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("TSAsExpression") && node.node("typeAnnotation").and_then(referenced_name).as_deref() == Some("const")
    })
}

fn literal_holder(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    if parent.is("ArrayExpression") {
        return Some(parent);
    }
    field_of(node, "ObjectExpression").and_then(|field| field.parent())
}

fn is_const_asserted_item(array: Node) -> bool {
    let outermost = *chain(array, literal_holder).last().unwrap_or(&array);
    array.parent().is_some_and(|parent| parent.is("ArrayExpression")) && is_const_assertion(outermost.parent())
}

fn returns_tuples(program: Node, array: Node) -> bool {
    let Some(callback) = callback_of(array) else {
        return false;
    };
    let function = callback.is("ArrowFunctionExpression") || callback.is("FunctionExpression");
    let Some(call) = callback.parent().filter(|call| function && call.is("CallExpression")) else {
        return false;
    };
    is_argument_of(callback, call)
        && !is_jsx_child(call)
        && is_tuple_type(
            program,
            callback.node("returnType").and_then(|kind| kind.node("typeAnnotation")),
        )
}

fn appended_list<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> Option<Node<'s>> {
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    if !property.name().is_some_and(|name| APPENDING.contains(&name.as_ref())) {
        return None;
    }
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    defs(scopes, object).first().map(|definition| definition.name)
}

fn is_appended_tuple(scopes: &Scopes, program: Node, array: Node) -> bool {
    let Some(call) = array
        .parent()
        .filter(|parent| parent.is("CallExpression") && is_argument_of(array, *parent))
    else {
        return false;
    };
    let Some(list) = call.node("callee").and_then(|callee| appended_list(scopes, callee)) else {
        return false;
    };
    is_tuple_list_type(program, binding_type(program, list))
}

fn is_tuple_typed(scopes: &Scopes, array: Node) -> bool {
    let Some(program) = program(array) else { return false };
    let parent = array.parent();
    is_tuple_type(program, expected_type(program, array))
        || parent.is_some_and(|parent| {
            parent.is("ArrayExpression") && is_tuple_list_type(program, expected_type(program, parent))
        })
        || is_const_asserted_item(array)
        || returns_tuples(program, array)
        || is_appended_tuple(scopes, program, array)
}

/// `isRecordItem`.
pub fn is_record_item(scopes: &Scopes, node: Node) -> bool {
    array_holding(node).is_some_and(|array| is_pair(array) || is_tuple_typed(scopes, array))
}
