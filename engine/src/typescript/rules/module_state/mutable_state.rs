//! `no-module-level-mutable-state`: a module-level `const` collection or object that the module mutates, or an
//! exported mutable collection without a readonly type. Composition roots are left alone.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-module-level-mutable-state";
const COLLECTIONS: [&str; 15] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Int8Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "Int16Array",
    "Uint16Array",
    "Int32Array",
    "Uint32Array",
    "Float32Array",
    "Float64Array",
    "BigInt64Array",
    "BigUint64Array",
];
const MUTATING_METHODS: [&str; 13] = [
    "set",
    "add",
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "clear",
    "delete",
];
const OBJECT_STATICS: [&str; 4] = ["assign", "defineProperty", "defineProperties", "setPrototypeOf"];
const REFLECT_STATICS: [&str; 4] = ["set", "defineProperty", "deleteProperty", "setPrototypeOf"];
const READONLY_TYPES: [&str; 3] = ["ReadonlyMap", "ReadonlySet", "ReadonlyArray"];
const MODULE_STATE: &str = "Module-level '{{name}}' is mutated, which is hidden shared state. Build a lookup table inside a function and return it, create shared state in the composition root and pass it in, or return a new value instead of mutating. An exception fits only when it is a deliberate per-process singleton.";
const EXPORTED_STATE: &str = "Module-level '{{name}}' is an exported mutable collection that any importer can change. If importers only read it, annotate it with a readonly type (`ReadonlySet<T>`, `ReadonlyMap<K, V>`, `readonly number[]`); otherwise build it inside a function and return it, or create it in the composition root and pass it in. An exception fits only when it is a deliberate per-process singleton.";

fn name(node: Option<Node>) -> String {
    node.and_then(|node| node.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn is_object_create(expression: Node) -> bool {
    let callee = expression
        .node("callee")
        .filter(|callee| expression.is("CallExpression") && callee.is("MemberExpression"));
    callee.is_some_and(|callee| name(callee.node("object")) == "Object" && name(callee.node("property")) == "create")
}

fn is_constructed(expression: Node, array: bool) -> bool {
    let callee = expression
        .node("callee")
        .filter(|callee| expression.is("NewExpression") && callee.is("Identifier"));
    callee.is_some_and(|callee| {
        let called = name(Some(callee));
        COLLECTIONS.contains(&called.as_str()) || (array && called == "Array")
    })
}

fn is_collection(initializer: Node) -> bool {
    let expression = unwrap(initializer, ASSERTION_FORMS);
    is_object_create(expression) || is_constructed(expression, false)
}

fn has_mutating_methods(initializer: Node) -> bool {
    let expression = unwrap(initializer, ASSERTION_FORMS);
    expression.is("ArrayExpression") || is_constructed(expression, true)
}

fn is_container(initializer: Node) -> bool {
    let expression = unwrap(initializer, ASSERTION_FORMS);
    expression.is("ArrayExpression")
        || expression.is("ObjectExpression")
        || is_object_create(expression)
        || is_constructed(expression, true)
}

fn outermost_member(identifier: Node) -> Node {
    let mut current = identifier;
    while let Some(parent) = current
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(current))
    {
        current = parent;
    }
    current
}

fn is_mutating_static_target(identifier: Node) -> bool {
    let Some(call) = identifier.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let first = call.list("arguments").first().copied().flatten();
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let method = name(callee.node("property"));
    let statics: &[&str] = match name(callee.node("object")).as_str() {
        "Object" => &OBJECT_STATICS,
        "Reflect" => &REFLECT_STATICS,
        _ => &[],
    };
    first == Some(identifier) && statics.contains(&method.as_str())
}

fn is_mutated_by(identifier: Node, own_methods_mutate: bool) -> bool {
    let member = outermost_member(identifier);
    if member == identifier {
        return is_mutating_static_target(identifier);
    }
    let Some(parent) = member.parent() else { return false };
    let mutating_call = parent.is("CallExpression")
        && parent.node("callee") == Some(member)
        && MUTATING_METHODS.contains(&name(member.node("property")).as_str())
        && (own_methods_mutate || member.node("object") != Some(identifier));
    mutating_call
        || (parent.is("AssignmentExpression") && parent.node("left") == Some(member))
        || parent.is("UpdateExpression")
        || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("delete"))
}

fn module_level_constants<'v>(program: Node<'v>) -> Vec<(Node<'v>, Node<'v>, Node<'v>)> {
    let mut found = Vec::new();
    for statement in program.nodes("body") {
        let statement = if statement.is("ExportNamedDeclaration") {
            statement.node("declaration")
        } else {
            Some(statement)
        };
        let Some(declaration) =
            statement.filter(|node| node.is("VariableDeclaration") && node.text("kind").as_deref() == Some("const"))
        else {
            continue;
        };
        for declarator in declaration.nodes("declarations") {
            let id = declarator.node("id").filter(|id| id.is("Identifier"));
            if let (Some(id), Some(init)) = (id, declarator.node("init").filter(|init| is_container(*init))) {
                found.push((declarator, id, init));
            }
        }
    }
    found
}

fn is_readonly_annotation(id: Node) -> bool {
    let annotation = id
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"));
    let Some(mut annotation) = annotation else { return false };
    while let Some(inner) = annotation
        .node("typeAnnotation")
        .filter(|_| annotation.is("TSParenthesizedType"))
    {
        annotation = inner;
    }
    if annotation.is("TSTypeOperator") {
        return annotation.text("operator").as_deref() == Some("readonly");
    }
    annotation.is("TSTypeReference")
        && annotation.node("typeName").is_some_and(|name| {
            name.is("Identifier") && READONLY_TYPES.contains(&name.name().unwrap_or_default().as_ref())
        })
}

fn alias_declarator(identifier: Node) -> Option<Node> {
    let parent = identifier.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    let constant = parent
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let plain = parent.node("init") == Some(identifier) && parent.node("id").is_some_and(|id| id.is("Identifier"));
    (plain && constant).then_some(parent)
}

fn references_with_aliases<'v>(scopes: &Scopes<'_, 'v>, id: Node<'v>) -> Vec<Node<'v>> {
    let mut variables: Vec<_> = scopes.variable_named(id).into_iter().collect();
    let mut identifiers = Vec::new();
    let mut index = 0;
    while index < variables.len() {
        let reads: Vec<Node> = scopes
            .references(variables[index])
            .into_iter()
            .map(|reference| reference.identifier)
            .collect();
        index += 1;
        for read in &reads {
            let alias = alias_declarator(*read)
                .and_then(|alias| alias.node("id"))
                .and_then(|alias| scopes.variable_named(alias));
            variables.extend(alias);
        }
        identifiers.extend(reads);
    }
    identifiers
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if is_composition_root(context, RULE) {
        return;
    }
    let mut found = Vec::new();
    for (declarator, id, init) in module_level_constants(view.program()) {
        let exported = declarator
            .parent()
            .and_then(|declaration| declaration.parent())
            .is_some_and(|parent| parent.is("ExportNamedDeclaration"));
        let message = if exported && is_collection(init) && !is_readonly_annotation(id) {
            EXPORTED_STATE
        } else {
            let own_methods_mutate = has_mutating_methods(init);
            if !references_with_aliases(scopes, id)
                .into_iter()
                .any(|identifier| is_mutated_by(identifier, own_methods_mutate))
            {
                continue;
            }
            MODULE_STATE
        };
        found.push((id.start(), id.end(), message.replace("{{name}}", &name(Some(id)))));
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
