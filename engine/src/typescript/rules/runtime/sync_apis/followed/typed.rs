//! `request-handlers/typed-handlers.mts`: functions whose types come from a web framework.
use crate::typescript::rules::react::{is_function, name_of, string_of};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const MODULES: [&str; 3] = ["express", "fastify", "next"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Request,
    Response,
    Handler,
}

fn role_of(name: &str) -> Option<Role> {
    match name {
        "express.Request" | "fastify.FastifyRequest" | "next.NextApiRequest" => Some(Role::Request),
        "express.Response" | "fastify.FastifyReply" | "next.NextApiResponse" => Some(Role::Response),
        "express.RequestHandler" | "express.ErrorRequestHandler" | "next.NextApiHandler" => Some(Role::Handler),
        _ => None,
    }
}

/// `FrameworkTypes`: the local names a file imports from the frameworks.
#[derive(Default)]
pub struct FrameworkTypes {
    named: HashMap<String, String>,
    namespaces: HashMap<String, String>,
}

pub fn framework_types(program: Node) -> FrameworkTypes {
    let mut types = FrameworkTypes::default();
    for statement in program.nodes("body") {
        let Some(module) = statement
            .node("source")
            .filter(|_| statement.is("ImportDeclaration"))
            .and_then(string_of)
        else {
            continue;
        };
        if !MODULES.contains(&module.as_str()) {
            continue;
        }
        for specifier in statement.nodes("specifiers") {
            let Some(local) = name_of(specifier.node("local")) else {
                continue;
            };
            if specifier.is("ImportSpecifier") {
                let imported = name_of(specifier.node("imported")).unwrap_or_default();
                types.named.insert(local, format!("{module}.{imported}"));
            } else {
                types.namespaces.insert(local, module.clone());
            }
        }
    }
    types
}

fn type_name(types: &FrameworkTypes, name: Node) -> Option<String> {
    if name.is("Identifier") {
        return types.named.get(name.name()?.as_ref()).cloned();
    }
    let left = name
        .node("left")
        .filter(|left| name.is("TSQualifiedName") && left.is("Identifier"))?;
    let module = types.namespaces.get(left.name()?.as_ref())?;
    Some(format!("{module}.{}", name_of(name.node("right"))?))
}

fn roles_of(types: &FrameworkTypes, annotated: Option<Node>, roles: &mut Vec<Role>) {
    let Some(kind) = annotated else { return };
    if kind.is("TSIntersectionType") {
        for part in kind.nodes("types") {
            roles_of(types, Some(part), roles);
        }
    } else if kind.is("TSTypeReference") {
        roles.extend(
            kind.node("typeName")
                .and_then(|name| type_name(types, name))
                .and_then(|name| role_of(&name)),
        );
    }
}

fn annotation_of<'v>(node: Node<'v>, key: &str) -> Option<Node<'v>> {
    node.node(key)?.node("typeAnnotation")
}

fn returned_from(function: Node) -> Option<Node> {
    let parent = function.parent()?;
    if parent.is("ArrowFunctionExpression") {
        return Some(parent).filter(|arrow| arrow.node("body") == Some(function));
    }
    if !parent.is("ReturnStatement") {
        return None;
    }
    parent.ancestors().find(|ancestor| is_function(*ancestor))
}

fn declared_type(function: Node) -> Option<Node> {
    let parent = function.parent()?;
    match parent.kind() {
        "TSSatisfiesExpression" | "TSAsExpression" => parent.node("typeAnnotation"),
        "VariableDeclarator" => annotation_of(parent.node("id")?, "typeAnnotation"),
        "PropertyDefinition" => annotation_of(parent, "typeAnnotation"),
        _ => annotation_of(returned_from(function)?, "returnType"),
    }
}

/// `isTypedHandler`.
pub fn is_typed_handler(types: &FrameworkTypes, function: Node) -> bool {
    if types.named.is_empty() && types.namespaces.is_empty() {
        return false;
    }
    let mut roles = Vec::new();
    for param in function.list("params").into_iter().flatten() {
        roles_of(types, annotation_of(param, "typeAnnotation"), &mut roles);
    }
    if roles.contains(&Role::Request) && roles.contains(&Role::Response) {
        return true;
    }
    let mut declared = Vec::new();
    roles_of(types, declared_type(function), &mut declared);
    declared.contains(&Role::Handler)
}
