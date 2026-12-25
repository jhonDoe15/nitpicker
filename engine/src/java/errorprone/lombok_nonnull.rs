//! The null checks Lombok writes at the start of a method for its `@NonNull` parameters (`HandleNonNull`): after any
//! `this(...)` or `super(...)` call, one `if (x == null) throw ...` per annotated parameter of a reference type, unless
//! the leading statements, delving into `try` and `synchronized` bodies, already check that parameter.
use super::Context;
use super::lombok_config::{NullCheck, null_check};
use super::nodes::unparenthesized;
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

const METHODS: &[&str] = &["method_declaration", "constructor_declaration"];
const PRIMITIVES: &[&str] = &["integral_type", "floating_point_type", "boolean_type"];

/// Where a `lombok.NonNull` annotation sits, as Lombok's handler sees it.
pub enum Placement<'t> {
    /// On a parameter of a method or constructor with a body: Lombok may add a null check for it.
    Parameter(Node<'t>),
    /// Somewhere Lombok writes nothing that written code sees (a field, a local, a lambda parameter, a method without
    /// a body, a component of a record whose canonical constructor Lombok writes).
    Nothing,
    /// A type-use position (`String @NonNull []`), or a component of a record that writes its canonical constructor:
    /// Error Prone reports on the check Lombok writes there at the position of the written annotation (#2819).
    Unmodelled,
}

/// The method a formal parameter belongs to, when Lombok's handler treats it as a method parameter.
fn method_of(parameter: Node) -> Option<Node> {
    let list = parent(parameter).filter(|list| list.kind() == "formal_parameters")?;
    parent(list).filter(|method| METHODS.contains(&method.kind()))
}

pub fn placement<'t>(annotation: Node<'t>) -> Placement<'t> {
    let Some(holder) = parent(annotation) else {
        return Placement::Nothing;
    };
    let parameter = parent(holder).filter(|parameter| {
        holder.kind() == "modifiers" && matches!(parameter.kind(), "formal_parameter" | "spread_parameter")
    });
    let Some(parameter) = parameter else {
        let in_parameter = crate::engine::source::ancestor(annotation, &["formal_parameter", "spread_parameter"]);
        return if in_parameter.is_some() {
            Placement::Unmodelled
        } else {
            Placement::Nothing
        };
    };
    if let Some(record) = parent(parameter)
        .and_then(parent)
        .filter(|owner| owner.kind() == "record_declaration")
    {
        return if writes_canonical(record) {
            Placement::Unmodelled
        } else {
            Placement::Nothing
        };
    }
    match method_of(parameter) {
        Some(method) if method.child_by_field_name("body").is_some() => Placement::Parameter(parameter),
        _ => Placement::Nothing,
    }
}

/// Whether a record writes its canonical constructor: a compact one, or one with a parameter per component.
pub(super) fn writes_canonical(record: Node) -> bool {
    let components = record
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let components = components
        .iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .count();
    let body = record
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    body.iter().any(|member| match member.kind() {
        "compact_constructor_declaration" => true,
        "constructor_declaration" => {
            let list = member
                .child_by_field_name("parameters")
                .map(named_children)
                .unwrap_or_default();
            list.iter()
                .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
                .count()
                == components
        }
        _ => false,
    })
}

fn name_of<'a>(context: &'a Context, parameter: Node) -> Option<&'a str> {
    let name = parameter.child_by_field_name("name").or_else(|| {
        let declarator = named_children(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")?;
        declarator.child_by_field_name("name")
    })?;
    Some(context.text(name))
}

/// Lombok's `returnVarNameIfNullCheck`: the variable a statement checks for null.
fn checked_name<'a>(context: &'a Context, statement: Node) -> Option<&'a str> {
    match statement.kind() {
        "expression_statement" => {
            let mut expression = named_children(statement)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))?;
            if expression.kind() == "assignment_expression"
                && expression
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "=")
            {
                expression = expression.child_by_field_name("right")?;
            }
            if expression.kind() != "method_invocation" {
                return None;
            }
            let name = context.text(expression.child_by_field_name("name")?);
            if name != "checkNotNull" && name != "requireNonNull" {
                return None;
            }
            let arguments = named_children(expression.child_by_field_name("arguments")?);
            let first = arguments.into_iter().find(|part| !part.kind().ends_with("comment"))?;
            (first.kind() == "identifier").then(|| context.text(first))
        }
        "if_statement" => {
            let mut then = statement.child_by_field_name("consequence")?;
            if then.kind() == "block" {
                then = named_children(then)
                    .into_iter()
                    .find(|part| !part.kind().ends_with("comment"))?;
            }
            if then.kind() != "throw_statement" {
                return None;
            }
            compared(context, statement.child_by_field_name("condition")?, "==")
        }
        "assert_statement" => compared(
            context,
            named_children(statement)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))?,
            "!=",
        ),
        _ => None,
    }
}

/// `x == null` (or `!=`): the name `x`.
fn compared<'a>(context: &'a Context, condition: Node, operator: &str) -> Option<&'a str> {
    let condition = unparenthesized(condition);
    let same = condition.kind() == "binary_expression"
        && condition
            .child_by_field_name("operator")
            .is_some_and(|op| context.text(op) == operator);
    let left = condition.child_by_field_name("left").filter(|_| same)?;
    let right = condition.child_by_field_name("right")?;
    (left.kind() == "identifier" && right.kind() == "null_literal").then(|| context.text(left))
}

/// The statements of a block, empty ones (`;`) included: they end Lombok's scan.
fn statements(block: Node) -> Vec<Node> {
    let statement = |part: &Node| (part.is_named() && !part.kind().ends_with("comment")) || part.kind() == ";";
    children(block).into_iter().filter(statement).collect()
}

/// Whether the method's leading statements already check the variable, as Lombok looks for them.
fn already_checked(context: &Context, body: Node, name: &str) -> bool {
    let mut list = statements(body);
    let mut at = 0;
    while let Some(statement) = list.get(at).copied() {
        at += 1;
        match statement.kind() {
            "explicit_constructor_invocation" => continue,
            "try_statement" | "try_with_resources_statement" | "synchronized_statement" => {
                let Some(inner) = statement
                    .child_by_field_name("body")
                    .or_else(|| children(statement).into_iter().find(|part| part.kind() == "block"))
                else {
                    return false;
                };
                list = statements(inner);
                at = 0;
                continue;
            }
            _ => {}
        }
        match checked_name(context, statement) {
            Some(checked) if checked == name => return true,
            Some(_) => {}
            None => return false,
        }
    }
    false
}

/// The parameters of a method Lombok writes a throwing null check for; none when the engine cannot tell (an
/// unreadable configuration). The other kinds of check (`assert`, `Objects.requireNonNull`,
/// `Preconditions.checkNotNull`) leave nothing Error Prone's checks take as checked.
pub fn checked_parameters<'t>(context: &Context, method: Node<'t>) -> Option<Vec<Node<'t>>> {
    let guarded = guarded_parameters(context, method);
    if guarded.is_empty() || null_check(&context.file.path)? != NullCheck::Throw {
        return Some(Vec::new());
    }
    Some(guarded)
}

/// The parameters of a method Lombok writes a null check of any kind for, whatever the configuration says.
pub fn guarded_parameters<'t>(context: &Context, method: Node<'t>) -> Vec<Node<'t>> {
    let Some(body) = method.child_by_field_name("body") else {
        return Vec::new();
    };
    let list = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let annotated = list
        .into_iter()
        .filter(|parameter| super::lombok_rewrites::non_null(context, *parameter));
    let reference = |parameter: &Node| {
        parameter.kind() == "spread_parameter"
            || parameter
                .child_by_field_name("type")
                .is_some_and(|kind| !PRIMITIVES.contains(&kind.kind()))
    };
    let unchecked =
        |parameter: &Node| name_of(context, *parameter).is_some_and(|name| !already_checked(context, body, name));
    annotated.filter(reference).filter(unchecked).collect()
}

/// Whether the file writes the class Lombok's configured null check calls by its full name (`java.util.Objects`,
/// `com.google.common.base.Preconditions`) outside its imports: Error Prone's `UnnecessarilyFullyQualified` fix then
/// also rewrites the generated calls and prints one of them, which is not modelled.
pub fn shares_qualified_name(context: &Context) -> bool {
    let name = match super::lombok_config::null_check_class(&context.file.path) {
        Some(name) => name,
        None => return false,
    };
    let text = &context.file.text;
    text.match_indices(name).any(|(at, _)| {
        let line = text[..at].rsplit('\n').next().unwrap_or_default();
        !line.trim_start().starts_with("import ")
    })
}

/// Whether Lombok's null checks in this method are modelled: they are when the configuration can be read.
pub fn modelled(context: &Context, method: Node) -> bool {
    checked_parameters(context, method).is_some()
}
