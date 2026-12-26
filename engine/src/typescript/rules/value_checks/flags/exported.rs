//! The name under which a function is exported, when the rule looks at it.
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

fn is_member(node: Node) -> bool {
    matches!(node.kind(), "MethodDefinition" | "PropertyDefinition")
}

fn is_export(node: Node) -> bool {
    matches!(node.kind(), "ExportNamedDeclaration" | "ExportDefaultDeclaration")
}

fn name_of(node: Option<Node>) -> Option<String> {
    node.and_then(|found| found.name()).map(Cow::into_owned)
}

fn is_public_member(member: Node) -> bool {
    !(member.is("MethodDefinition") && member.text("kind").as_deref() != Some("method"))
        && !member.flag("override")
        && !matches!(member.text("accessibility").as_deref(), Some("private" | "protected"))
        && !member.node("key").is_some_and(|key| key.is("PrivateIdentifier"))
}

fn supplied_by_supertype(member: Node) -> bool {
    let owner = member.parent().and_then(|body| body.parent());
    let heritage =
        owner.is_some_and(|class| class.node("superClass").is_some() || !class.nodes("implements").is_empty());
    let name = name_of(member.node("key")).unwrap_or_default();
    heritage || (member.flag("static") && (name.starts_with("create") || name.starts_with("valueOf")))
}

fn is_exported_method(property: Node) -> bool {
    let object = property.parent();
    property.text("kind").as_deref() == Some("init")
        && object.is_some_and(|object| {
            object.is("ObjectExpression")
                && object
                    .parent()
                    .is_some_and(|holder| matches!(holder.kind(), "VariableDeclarator" | "ExportDefaultDeclaration"))
        })
}

fn declared_name(statement: Node) -> Option<String> {
    let declaration = if is_export(statement) {
        statement.node("declaration")?
    } else {
        statement
    };
    if declaration.is("VariableDeclaration") {
        return name_of(
            declaration
                .nodes("declarations")
                .first()
                .and_then(|declarator| declarator.node("id")),
        );
    }
    name_of(declaration.node("id"))
}

fn is_exported_statement(program: Node, statement: Node) -> bool {
    if is_export(statement) {
        return true;
    }
    let Some(name) = declared_name(statement) else {
        return false;
    };
    program.is("Program")
        && program.nodes("body").iter().any(|other| {
            other.is("ExportNamedDeclaration")
                && other.node("source").is_none()
                && other
                    .nodes("specifiers")
                    .iter()
                    .any(|specifier| name_of(specifier.node("local")).as_deref() == Some(name.as_str()))
        })
}

fn owner_name(node: Node) -> Option<String> {
    let parent = node.parent()?;
    if is_member(parent) || parent.is("Property") {
        return name_of(parent.node("key"));
    }
    if parent.is("VariableDeclarator") {
        return name_of(parent.node("id"));
    }
    name_of(node.node("id"))
}

/// An exported function: its name, and the node its documentation comment stands before.
pub struct Exported<'v> {
    pub owner: String,
    pub documented: Node<'v>,
}

pub fn exported_function(node: Node<'_>) -> Option<Exported<'_>> {
    let owner = exported_function_name(node)?;
    let method = node.parent().filter(|parent| parent.is("MethodDefinition"));
    let documented = method.or_else(|| statement_of(node))?;
    Some(Exported { owner, documented })
}

fn statement_of(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::once(node)
        .chain(node.ancestors())
        .find(|each| each.parent().is_some_and(|up| up.is("Program")))
}

fn exported_function_name(node: Node) -> Option<String> {
    if node.ancestors().any(is_function) {
        return None;
    }
    let parent = node.parent()?;
    let member = is_member(parent).then_some(parent);
    let statement = statement_of(node)?;
    if !is_exported_statement(statement.parent()?, statement) {
        return None;
    }
    if let Some(member) = member {
        return if is_public_member(member) && !supplied_by_supertype(member) {
            owner_name(node)
        } else {
            None
        };
    }
    if parent.is("Property") {
        return if is_exported_method(parent) {
            owner_name(node)
        } else {
            None
        };
    }
    let direct = parent.is("Program") || parent.is("VariableDeclarator") || is_export(parent);
    direct.then(|| owner_name(node).unwrap_or_else(|| "default".to_string()))
}

/// The factory-name pattern: `set`, `with` or `from` before an upper-case letter or underscore, `of`, `builder`.
pub fn is_factory_name(name: &str) -> bool {
    let prefixed = ["set", "with", "from"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.is_ascii_uppercase() || next == '_')
    });
    prefixed || name == "of" || name == "builder"
}
