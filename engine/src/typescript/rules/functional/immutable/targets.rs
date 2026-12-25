//! What the rule visits (functions and signatures, variable declarators, class properties) and the compiler node
//! typescript-estree maps each checked ESTree node to: the node `getTypeImmutabilityOfNode` reads `.type` from, or
//! asks the type of.
use super::shapes::{Data, NodeRef, is_error_type};
use super::{Cache, Found, below, rate, readonly_suggestion};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::tables::kind;
use std::rc::Rc;

const FUNCTIONS: [&str; 9] = [
    "ArrowFunctionExpression",
    "FunctionDeclaration",
    "FunctionExpression",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "TSFunctionType",
    "TSMethodSignature",
];

fn node_ref(handle: &str) -> Option<NodeRef> {
    let (index, _, path) = parse_handle(handle)?;
    Some(NodeRef {
        path: Rc::from(path),
        index,
    })
}

fn compiler_node(types: &mut Types, compiler_kind: Option<u32>, node: Node) -> Option<NodeRef> {
    let handle = types.handle_at(compiler_kind, node.start(), node.end())?;
    node_ref(&handle)
}

fn child(types: &mut Types, node: &NodeRef, name: &str) -> Option<NodeRef> {
    let table = types.table_of(&node.path)?;
    table.child(node.index, name).map(|index| NodeRef {
        path: Rc::clone(&node.path),
        index,
    })
}

fn listed(types: &mut Types, node: &NodeRef, name: &str) -> Vec<Option<NodeRef>> {
    let Some(table) = types.table_of(&node.path) else {
        return Vec::new();
    };
    table
        .listed(node.index, name)
        .into_iter()
        .map(|index| {
            Some(NodeRef {
                path: Rc::clone(&node.path),
                index,
            })
        })
        .collect()
}

/// A parameter of a function: its `Parameter`, or that node's name for an identifier or a binding pattern.
fn parameter_node(types: &mut Types, parameter: Node, outer: Node) -> Option<NodeRef> {
    let declared = compiler_node(types, Some(kind::PARAMETER), outer)?;
    match parameter.kind() {
        "Identifier" | "ObjectPattern" | "ArrayPattern" => child(types, &declared, "name"),
        _ => Some(declared),
    }
}

/// An element of a declarator's binding pattern: the `BindingElement`, or its name for an identifier or a pattern
/// in an array pattern.
fn element_node(
    types: &mut Types,
    pattern: &NodeRef,
    position: usize,
    element: Node,
    in_array: bool,
) -> Option<NodeRef> {
    let binding = listed(types, pattern, "elements").into_iter().nth(position).flatten()?;
    let named = in_array && matches!(element.kind(), "Identifier" | "ObjectPattern" | "ArrayPattern");
    if named {
        child(types, &binding, "name")
    } else {
        Some(binding)
    }
}

/// `getTypeImmutabilityOfNode`: the node's `.type` when it has one, else its type with the base constraint.
fn immutability_at(types: &mut Types, cache: &mut Cache, node: Option<NodeRef>) -> Option<f64> {
    let Some(node) = node else {
        types.refuse("no compiler node for a checked node");
        return None;
    };
    if let Some(written) = child(types, &node, "type") {
        let handle = types.table_of(&written.path)?.handle(written.index, &written.path);
        let Some(kind) = types.type_from_node(&handle) else {
            types.refuse("a type node has no type");
            return None;
        };
        if is_error_type(&kind) {
            types.refuse("ErrorType encountered.");
            return None;
        }
        return Some(rate(
            types,
            cache,
            Data {
                kind,
                node: Some(written),
            },
            false,
        ));
    }
    let handle = types.table_of(&node.path)?.handle(node.index, &node.path);
    let Some(found) = types.type_of(&handle) else {
        types.refuse("a checked node has no type");
        return None;
    };
    let kind = types.base_constraint(&found).unwrap_or(found);
    if is_error_type(&kind) {
        return Some(f64::NAN);
    }
    Some(rate(types, cache, Data { kind, node: None }, false))
}

/// `isInFunctionBody`: some function holds the node in its body.
fn is_in_function_body(node: Node) -> bool {
    let mut child = node;
    for ancestor in node.ancestors() {
        if is_function(ancestor) && ancestor.node("body") == Some(child) {
            return true;
        }
        child = ancestor;
    }
    false
}

pub fn visit(types: &mut Types, cache: &mut Cache, node: Node, found: &mut Vec<Found>) {
    if FUNCTIONS.contains(&node.kind()) {
        function(types, cache, node, found);
    } else if node.is("PropertyDefinition") || node.is("VariableDeclarator") {
        variable(types, cache, node, found);
    }
}

fn is_guarded_parameter(function: Node, parameter: Node) -> bool {
    let Some(predicate) = function
        .node("returnType")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .filter(|predicate| predicate.is("TSTypePredicate"))
    else {
        return false;
    };
    let name = predicate
        .node("parameterName")
        .filter(|name| name.is("Identifier"))
        .and_then(|name| name.text("name"));
    parameter.is("Identifier") && name.is_some() && parameter.text("name") == name
}

fn function(types: &mut Types, cache: &mut Cache, node: Node, found: &mut Vec<Found>) {
    for parameter in node.nodes("params") {
        let property = parameter.is("TSParameterProperty");
        let actual = if property {
            parameter.node("parameter")
        } else {
            Some(parameter)
        };
        let Some(actual) = actual else { continue };
        if property && !parameter.flag("readonly") {
            found.push(readonly_suggestion(parameter, actual));
            continue;
        }
        if is_guarded_parameter(node, actual) {
            continue;
        }
        let target = parameter_node(types, actual, parameter);
        let Some(immutability) = immutability_at(types, cache, target) else {
            return;
        };
        found.extend(below("Parameter", immutability, actual));
    }
    return_type(types, cache, node, found);
}

fn function_compiler_kind(node: Node) -> u32 {
    match node.kind() {
        "FunctionDeclaration" => return kind::FUNCTION_DECLARATION,
        "ArrowFunctionExpression" => return kind::ARROW_FUNCTION,
        _ => {}
    }
    let Some(parent) = node.parent().filter(|parent| parent.node("value") == Some(node)) else {
        return kind::FUNCTION_EXPRESSION;
    };
    let method = parent.is("MethodDefinition")
        || parent.is("TSAbstractMethodDefinition")
        || (parent.is("Property") && (parent.flag("method") || parent.text("kind").as_deref() != Some("init")));
    if !method {
        return kind::FUNCTION_EXPRESSION;
    }
    match parent.text("kind").as_deref() {
        Some("constructor") => kind::CONSTRUCTOR,
        Some("get") => kind::GET_ACCESSOR,
        Some("set") => kind::SET_ACCESSOR,
        _ => kind::METHOD_DECLARATION,
    }
}

fn return_type(types: &mut Types, cache: &mut Cache, node: Node, found: &mut Vec<Found>) {
    let annotation = node.node("returnType");
    let written = annotation.and_then(|annotation| annotation.node("typeAnnotation"));
    if let (Some(annotation), Some(written)) = (annotation, written)
        && !written.is("TSTypePredicate")
    {
        let target = compiler_node(types, None, written);
        let Some(immutability) = immutability_at(types, cache, target) else {
            return;
        };
        found.extend(below("Return type", immutability, annotation));
        return;
    }
    if !is_function(node) {
        return;
    }
    let Some(declared) = compiler_node(types, Some(function_compiler_kind(node)), node) else {
        types.refuse("no compiler node for a function");
        return;
    };
    let handle = types
        .table_of(&declared.path)
        .map(|table| table.handle(declared.index, &declared.path))
        .unwrap_or_default();
    let Some(function_type) = types.type_of(&handle) else {
        types.refuse("a function has no type");
        return;
    };
    let function_type = types.base_constraint(&function_type).unwrap_or(function_type);
    let returned = types.call_return_types(&function_type);
    if returned.len() != 1 || types.is_overload_implementation(&handle) {
        return;
    }
    if is_error_type(&returned[0]) {
        types.refuse("ErrorType encountered.");
        return;
    }
    let immutability = rate(
        types,
        cache,
        Data {
            kind: returned[0].clone(),
            node: None,
        },
        true,
    );
    if types.refused.is_some() {
        return;
    }
    let reported = node.node("id").unwrap_or(node);
    found.extend(below("Return type", immutability, reported));
}

fn variable(types: &mut Types, cache: &mut Cache, node: Node, found: &mut Vec<Found>) {
    if is_in_function_body(node) {
        return;
    }
    let property = node.is("PropertyDefinition");
    if property && !node.flag("readonly") {
        if let Some(key) = node.node("key") {
            found.push(readonly_suggestion(node, key));
        }
        return;
    }
    let (what, holder) = if property {
        ("Property", Some(node))
    } else {
        ("Variable", node.node("id"))
    };
    let Some(holder) = holder else { return };
    let declared = if property {
        compiler_node(types, Some(kind::PROPERTY_DECLARATION), node)
    } else {
        compiler_node(types, Some(kind::VARIABLE_DECLARATION), node)
            .and_then(|declaration| child(types, &declaration, "name"))
    };
    let pattern = holder.is("ArrayPattern") || holder.is("ObjectPattern");
    if !pattern {
        let Some(immutability) = immutability_at(types, cache, declared) else {
            return;
        };
        found.extend(below(what, immutability, holder));
        return;
    }
    let in_array = holder.is("ArrayPattern");
    let elements = if in_array {
        holder.list("elements")
    } else {
        holder.list("properties")
    };
    let Some(declared) = declared else {
        types.refuse("no compiler node for a binding pattern");
        return;
    };
    for (position, element) in elements.into_iter().enumerate() {
        let Some(element) = element else { continue };
        let target = element_node(types, &declared, position, element, in_array);
        let Some(immutability) = immutability_at(types, cache, target) else {
            return;
        };
        found.extend(below(what, immutability, element));
    }
}
