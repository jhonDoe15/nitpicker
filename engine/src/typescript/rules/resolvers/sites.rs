//! `resolverSite`: the function of a GraphQL field resolver and the name of its parent type, for a decorated
//! method of a resolver class (Nest, TypeGraphQL) or a field of a resolver map (Apollo, GraphQL Tools, Yoga,
//! Mercurius).
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::imports::ImportedBinding;
use crate::typescript::rules::writes::syntax::{static_key, string_value, unwrapped};
use regex::Regex;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

const CLASS_PACKAGES: [&str; 2] = ["@nestjs/graphql", "type-graphql"];
const FIELD_DECORATORS: [&str; 3] = ["ResolveField", "FieldResolver", "ResolveProperty"];
const PARENT_DECORATORS: [&str; 2] = ["Parent", "Root"];
const ROOT_TYPES: [&str; 3] = ["Query", "Mutation", "Subscription"];

static SERVER_PACKAGES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:@apollo/|@graphql-tools/|apollo-server|graphql-yoga$|graphql-tools$|mercurius$)").expect("pattern")
});
static RESOLVERS_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)resolvers$").expect("pattern"));

pub struct Site<'v> {
    pub function: Node<'v>,
    pub parent: String,
}

pub type Bindings = HashMap<String, ImportedBinding>;

fn is_callback(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

/// The first decorator of the node that is one of the names imported from a resolver class package, as its
/// callee and arguments.
fn decorator_named<'v>(bindings: &Bindings, node: Node<'v>, names: &[&str]) -> Option<(Node<'v>, Vec<Node<'v>>)> {
    node.nodes("decorators")
        .into_iter()
        .filter_map(|decorator| decorator.node("expression"))
        .find_map(|expression| {
            let (callee, arguments) = if expression.is("CallExpression") {
                (expression.node("callee")?, expression.nodes("arguments"))
            } else {
                (expression, Vec::new())
            };
            let binding = callee
                .name()
                .filter(|_| callee.is("Identifier"))
                .and_then(|name| bindings.get(name.as_ref()))?;
            (CLASS_PACKAGES.contains(&binding.module.as_str()) && names.contains(&binding.name.as_str()))
                .then_some((callee, arguments))
        })
}

fn type_name_of(argument: Option<Node>) -> Option<String> {
    let mut value = unwrapped(argument?);
    while value.is("ArrowFunctionExpression") {
        value = unwrapped(value.node("body")?);
    }
    if value.is("Identifier") {
        value.name().map(Cow::into_owned)
    } else {
        string_value(Some(value))
    }
}

fn parameter_type(parameter: Node) -> Option<String> {
    let reference = parameter.node("typeAnnotation")?.node("typeAnnotation")?;
    let name = reference
        .node("typeName")
        .filter(|name| reference.is("TSTypeReference") && name.is("Identifier"))?;
    name.name().map(Cow::into_owned)
}

fn parent_from_parameters(bindings: &Bindings, function: Node) -> Option<String> {
    let holder = function
        .nodes("params")
        .into_iter()
        .find(|parameter| decorator_named(bindings, *parameter, &PARENT_DECORATORS).is_some())?;
    parameter_type(holder)
}

fn class_site<'v>(bindings: &Bindings, method: Node<'v>) -> Option<Site<'v>> {
    let owner = method.parent()?.parent()?;
    let function = method.node("value")?;
    if decorator_named(bindings, method, &FIELD_DECORATORS).is_none() || !function.is("FunctionExpression") {
        return None;
    }
    let named = decorator_named(bindings, owner, &["Resolver"])
        .and_then(|(_, arguments)| type_name_of(arguments.first().copied()));
    let parent = named.or_else(|| parent_from_parameters(bindings, function))?;
    Some(Site { function, parent })
}

fn uses_server_package(bindings: &Bindings) -> bool {
    bindings
        .values()
        .any(|binding| SERVER_PACKAGES.is_match(&binding.module))
}

fn is_resolver_map(map: Node) -> bool {
    let Some(holder) = map.parent() else { return false };
    if holder.is("Property") {
        return static_key(holder).as_deref() == Some("resolvers");
    }
    let declarator = if holder.is("TSSatisfiesExpression") || holder.is("TSAsExpression") {
        holder.parent()
    } else {
        Some(holder)
    };
    let Some(id) = declarator
        .filter(|declarator| declarator.is("VariableDeclarator"))
        .and_then(|declarator| declarator.node("id"))
    else {
        return false;
    };
    id.is("Identifier") && id.name().is_some_and(|name| RESOLVERS_NAME.is_match(&name))
}

fn field_function(property: Node) -> Option<Node> {
    let value = unwrapped(property.node("value")?);
    if is_callback(value) {
        return Some(value);
    }
    if !value.is("ObjectExpression") {
        return None;
    }
    let resolve = value
        .nodes("properties")
        .into_iter()
        .find(|each| each.is("Property") && static_key(*each).as_deref() == Some("resolve"))?;
    Some(unwrapped(resolve.node("value")?)).filter(|handler| is_callback(*handler))
}

fn map_site<'v>(bindings: &Bindings, property: Node<'v>) -> Option<Site<'v>> {
    let type_property = property.parent()?.parent().filter(|holder| holder.is("Property"))?;
    let map = type_property.parent().filter(|map| map.is("ObjectExpression"))?;
    let parent = static_key(type_property).filter(|parent| !ROOT_TYPES.contains(&parent.as_str()))?;
    let function = field_function(property)?;
    static_key(property).filter(|field| !field.starts_with("__"))?;
    (is_resolver_map(map) && uses_server_package(bindings)).then_some(Site { function, parent })
}

pub fn resolver_site<'v>(bindings: &Bindings, node: Node<'v>) -> Option<Site<'v>> {
    match node.kind() {
        "MethodDefinition" => class_site(bindings, node),
        "Property" => map_site(bindings, node),
        _ => None,
    }
}
