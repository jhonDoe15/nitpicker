//! `typed-fields`: class-validator fields with presence decorators only, and the opaque fields of the type a typia
//! validator checks.
use super::library_nodes::chain_base;
use crate::typescript::rules::api_shape::bare_type;
use crate::typescript::rules::boundaries::schema_receivers::Receivers;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::{Binding, is_from_packages, of_definition};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const PRESENCE_DECORATORS: [&str; 4] = ["Allow", "IsOptional", "IsDefined", "ValidateIf"];
const CLASS_VALIDATOR: [&str; 1] = ["class-validator"];
const NON_VALIDATING_PACKAGES: [&str; 2] = ["class-transformer", "@nestjs/swagger"];
const OPAQUE_CONTAINERS: [&str; 6] = ["Array", "ReadonlyArray", "Record", "Partial", "Map", "Set"];
const MAX_DEPTH: usize = 6;

static TYPIA_VALIDATORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?i-u:(create)?(assert|is|equals|validate))").expect("pattern"));

impl<'v> Receivers<'_, 'v, '_> {
    fn binding_from(&self, identifier: Node<'v>, packages: &[&str]) -> Option<Binding> {
        self.defs(identifier)
            .iter()
            .flatten()
            .filter_map(of_definition)
            .find(|binding| is_from_packages(&binding.source, packages))
    }

    /// `(validator, name)` of a decorator from class-validator or a package that does not validate.
    fn decorator_binding(&self, decorator: Node<'v>) -> Option<(bool, Option<String>)> {
        let expression = decorator.node("expression")?;
        let expression = if expression.is("CallExpression") {
            expression.node("callee")?
        } else {
            expression
        };
        let base = chain_base(expression);
        if !base.is("Identifier") {
            return None;
        }
        let name = expression
            .node("property")
            .filter(|_| expression.is("MemberExpression"))
            .and_then(|property| property.name())
            .map(|name| name.into_owned());
        if let Some(validator) = self.binding_from(base, &CLASS_VALIDATOR) {
            return Some((true, name.or(validator.name)));
        }
        self.binding_from(base, &NON_VALIDATING_PACKAGES).map(|_| (false, name))
    }

    /// `presenceOnlyDecorators`: the decorators, as written, when every class-validator decorator only marks presence.
    pub fn presence_only_decorators(&self, property: Node<'v>) -> Option<String> {
        let bindings: Vec<Option<(bool, Option<String>)>> = property
            .nodes("decorators")
            .into_iter()
            .map(|decorator| self.decorator_binding(decorator))
            .collect();
        if bindings.iter().any(Option::is_none) {
            return None;
        }
        let validators: Vec<Option<String>> = bindings
            .into_iter()
            .flatten()
            .filter(|(validator, _)| *validator)
            .map(|(_, name)| name)
            .collect();
        let presence = validators
            .iter()
            .all(|name| name.as_deref().is_some_and(|name| PRESENCE_DECORATORS.contains(&name)));
        (!validators.is_empty() && presence).then(|| {
            validators
                .iter()
                .map(|name| format!("@{}()", name.as_deref().unwrap_or("")))
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    /// `typiaTypeArgument`: the type a typia validator call checks.
    pub fn typia_type_argument(&self, call: Node<'v>) -> Option<Node<'v>> {
        let callee = call.node("callee")?;
        let base = chain_base(callee);
        let binding = base
            .is("Identifier")
            .then(|| self.binding_from(base, &["typia"]))
            .flatten()?;
        let member = callee.is("MemberExpression") && !callee.flag("computed");
        let name = if member {
            callee
                .node("property")
                .and_then(|property| property.name())
                .map(|name| name.into_owned())
        } else {
            binding.name
        };
        if !TYPIA_VALIDATORS.is_match(name.as_deref().unwrap_or("")) {
            return None;
        }
        call.node("typeArguments")
            .and_then(|arguments| arguments.nodes("params").first().copied())
            .map(bare_type)
    }
}

/// Members of a type by the node that holds them: a type literal or an interface body.
type Members<'v> = Option<Node<'v>>;

fn declarations_by_name(program: Node) -> HashMap<String, Node> {
    let mut declarations = HashMap::new();
    for statement in program.nodes("body") {
        let declaration = if statement.is("ExportNamedDeclaration") {
            statement.node("declaration")
        } else {
            Some(statement)
        };
        let Some(declaration) = declaration else { continue };
        let held = match declaration.kind() {
            "TSInterfaceDeclaration" => declaration.node("body"),
            "TSTypeAliasDeclaration" => declaration.node("typeAnnotation").map(bare_type),
            _ => None,
        };
        if let (Some(name), Some(held)) = (declaration.node("id").and_then(|id| id.name()), held) {
            declarations.insert(name.into_owned(), held);
        }
    }
    declarations
}

fn reference_name(kind: Node) -> Option<String> {
    let name = kind
        .node("typeName")
        .filter(|name| kind.is("TSTypeReference") && name.is("Identifier"))?;
    name.name().map(|name| name.into_owned())
}

fn type_arguments(kind: Node) -> Vec<Node> {
    let arguments = kind.node("typeArguments").filter(|_| kind.is("TSTypeReference"));
    arguments
        .map(|arguments| arguments.nodes("params"))
        .unwrap_or_default()
        .into_iter()
        .map(bare_type)
        .collect()
}

fn is_container(kind: Node) -> bool {
    reference_name(kind).is_some_and(|name| OPAQUE_CONTAINERS.contains(&name.as_str()))
}

fn parts(kind: Node) -> Option<Vec<Node>> {
    match kind.kind() {
        "TSArrayType" => Some(kind.node("elementType").map(bare_type).into_iter().collect()),
        "TSUnionType" => Some(kind.nodes("types").into_iter().map(bare_type).collect()),
        _ if is_container(kind) => Some(type_arguments(kind)),
        _ => None,
    }
}

fn is_opaque(kind: Node) -> bool {
    let mut pending = vec![kind];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if current.is("TSUnknownKeyword") || current.is("TSAnyKeyword") {
            return true;
        }
        pending.extend(parts(current).unwrap_or_default());
    }
    false
}

fn object_types(kind: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![kind];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        match parts(current) {
            Some(inner) => pending.extend(inner),
            None => found.push(current),
        }
    }
    found
}

fn members_of<'v>(kind: Node<'v>, declarations: &HashMap<String, Node<'v>>) -> Members<'v> {
    if kind.is("TSTypeLiteral") {
        return Some(kind);
    }
    let declared = reference_name(kind).and_then(|name| declarations.get(&name).copied())?;
    (declared.is("TSInterfaceBody") || declared.is("TSTypeLiteral")).then_some(declared)
}

fn property_types(holder: Node) -> Vec<(Node, Node)> {
    let members = if holder.is("TSInterfaceBody") {
        holder.nodes("body")
    } else {
        holder.nodes("members")
    };
    members
        .into_iter()
        .filter(|member| member.is("TSPropertySignature"))
        .filter_map(|member| {
            member
                .node("typeAnnotation")
                .and_then(|annotation| annotation.node("typeAnnotation"))
                .map(|kind| (member, bare_type(kind)))
        })
        .collect()
}

/// `opaqueTypeFields`: the members typed `unknown` or `any` (also in lists, unions and records) of a type and the
/// object types it nests, each type looked at once.
pub fn opaque_type_fields<'v>(program: Node<'v>, root: Node<'v>) -> Vec<(Node<'v>, Node<'v>)> {
    let declarations = declarations_by_name(program);
    let mut fields = Vec::new();
    let mut seen: Vec<Node> = Vec::new();
    let mut pending = vec![(root, 0)];
    let mut index = 0;
    while index < pending.len() {
        let (kind, depth) = pending[index];
        index += 1;
        let groups: Vec<Members> = if depth > MAX_DEPTH {
            Vec::new()
        } else {
            object_types(kind)
                .into_iter()
                .map(|part| members_of(part, &declarations))
                .collect()
        };
        let unseen: Vec<(Node, Node)> = groups
            .iter()
            .flatten()
            .filter(|holder| !seen.contains(holder))
            .flat_map(|holder| property_types(*holder))
            .collect();
        seen.extend(groups.iter().flatten().copied());
        for (member, kind) in unseen {
            if is_opaque(kind) {
                fields.push((member, kind));
            } else {
                pending.push((kind, depth + 1));
            }
        }
    }
    fields
}
