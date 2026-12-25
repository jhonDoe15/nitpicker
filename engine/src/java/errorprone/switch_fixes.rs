//! What `StatementSwitchToExpressionSwitch` and `RefactorSwitch` both need to print their fixes: the symbol an assignment
//! writes, the variable declared just before the switch that the fix folds into it, and how a declaration renders.
use super::Context;
use super::flogger::{compile_time_constant, declaration_of};
use super::switch_scope::uses_original;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// What the engine knows about a condition of Error Prone's analysis.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Answer {
    Yes,
    No,
    Maybe,
}

impl Answer {
    pub(super) fn of(value: bool) -> Answer {
        if value { Answer::Yes } else { Answer::No }
    }
}

/// `ASTHelpers.getSymbol` of an assignment target: a local variable by its declaration, or a field by its owner.
#[derive(PartialEq)]
enum Symbol {
    Local(usize),
    /// A local the engine finds no declaration for (a catch, loop, lambda or pattern variable): by its name.
    Named(String),
    Field(String, String),
    /// An array element, or another expression with no symbol.
    Nothing,
}

fn field_of(owner: Option<Type>, name: &str, context: &Context) -> Option<Symbol> {
    let Some(Type::Class(class, _)) = owner else {
        return None;
    };
    let (info, field) = context.resolver.index.field(&class, name)?;
    Some(Symbol::Field(info.name.clone(), field.name.clone()))
}

fn symbol(context: &Context, target: Node) -> Option<Symbol> {
    match target.kind() {
        "identifier" => {
            if let Some((declaration, declarator)) = declaration_of(context, target) {
                return Some(Symbol::Local(declarator.unwrap_or(declaration).id()));
            }
            match context.resolver.binding(target, context.text(target))? {
                Binding::Field(_, info, field) => Some(Symbol::Field(info.name.clone(), field.name.clone())),
                Binding::Local(_) => Some(Symbol::Named(context.text(target).to_string())),
            }
        }
        "field_access" => {
            let (object, field) = (
                target.child_by_field_name("object")?,
                target.child_by_field_name("field")?,
            );
            let owner = match context.resolver.receiver(object)? {
                Receiver::Value(kind) => Some(kind),
                Receiver::Static(class) => Some(Type::class(&class)),
            };
            field_of(owner, context.text(field), context)
        }
        "array_access" | "parenthesized_expression" => Some(Symbol::Nothing),
        _ => None,
    }
}

/// `isCompatibleWithFirstAssignment`: the first target has a symbol and the other target has the same one.
pub(super) fn same_symbol(context: &Context, first: Node, other: Node) -> Answer {
    match (symbol(context, first), symbol(context, other)) {
        (Some(Symbol::Nothing), _) => Answer::No,
        (Some(first), Some(other)) => Answer::of(first == other),
        _ => Answer::Maybe,
    }
}

/// The statements of the block that holds the switch, up to the switch, when javac sees a block there.
fn preceding(switch: Node) -> Vec<Node> {
    let Some(holder) = parent(switch) else {
        return Vec::new();
    };
    if !matches!(holder.kind(), "block" | "constructor_body") {
        return Vec::new();
    }
    let statements = children(holder).into_iter().filter(|part| {
        (part.is_named() || part.kind() == ";") && !matches!(part.kind(), "line_comment" | "block_comment")
    });
    statements.take_while(|part| part.id() != switch.id()).collect()
}

fn declarators(declaration: Node) -> Vec<Node> {
    children(declaration)
        .into_iter()
        .filter(|part| part.kind() == "variable_declarator")
        .collect()
}

/// Whether an identifier is a use of a variable: not a declared name, a member name, a label or an annotation key.
pub(super) fn is_variable_use(identifier: Node) -> bool {
    let Some(holder) = parent(identifier) else { return true };
    let named = |field: &str| {
        holder
            .child_by_field_name(field)
            .is_some_and(|part| part.id() == identifier.id())
    };
    match holder.kind() {
        "method_invocation" => !named("name"),
        "field_access" => !named("field"),
        "variable_declarator"
        | "formal_parameter"
        | "catch_formal_parameter"
        | "spread_parameter"
        | "resource"
        | "enhanced_for_statement" => !named("name"),
        "lambda_expression" => !named("parameters"),
        "element_value_pair" => !named("key"),
        "method_reference" => holder.named_child(0).is_some_and(|first| first.id() == identifier.id()),
        "inferred_parameters" | "type_pattern" | "record_pattern_component" => false,
        "break_statement" | "continue_statement" | "labeled_statement" => false,
        _ => true,
    }
}

fn enum_type(context: &Context, kind: &Type) -> bool {
    matches!(kind, Type::Class(class, _) if context.resolver.index.get(class).is_some_and(|info| info.enum_constants.is_some()))
}

/// `SwitchUtils.noReadsOfVariable`: no use of the name inside the switch except as the whole target of a plain `=`.
fn no_reads(context: &Context, switch: Node, name: &str) -> bool {
    let mut read = false;
    walk(switch, |node| {
        if node.kind() != "identifier"
            || context.text(node) != name
            || !is_variable_use(node)
            || !uses_original(context, node, switch, name)
        {
            return;
        }
        let written = parent(node).is_some_and(|holder| {
            holder.kind() == "assignment_expression"
                && holder
                    .child_by_field_name("left")
                    .is_some_and(|left| left.id() == node.id())
                && holder
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "=")
        });
        read |= !written;
    });
    !read
}

/// `findCombinableVariableTree`: the declaration just before the switch, of one variable, that the assignment switch
/// can declare instead. Its value must be a compile-time constant (or, for `RefactorSwitch`, any enum value).
pub(super) fn combinable<'t>(
    context: &Context,
    switch: Node<'t>,
    target: Node,
    enum_values: bool,
) -> Result<Option<(Node<'t>, Node<'t>)>, ()> {
    let statements = preceding(switch);
    let Some(last) = statements.last().copied() else {
        return Ok(None);
    };
    if last.kind() != "local_variable_declaration" {
        return Ok(None);
    }
    let [declarator] = declarators(last)[..] else {
        return Ok(None);
    };
    let Some(name) = declarator.child_by_field_name("name").map(|name| context.text(name)) else {
        return Err(());
    };
    if let Some(value) = declarator.child_by_field_name("value") {
        if !compile_time_constant(context, value) {
            if !enum_values || value.kind() == "array_initializer" {
                return Ok(None);
            }
            let declared = last.child_by_field_name("type").filter(|written| {
                context.text(*written) != "var" && declarator.child_by_field_name("dimensions").is_none()
            });
            let enum_valued = match context.resolver.type_of(value).or_else(|| {
                declared
                    .and_then(|written| context.resolver.type_node(written))
                    .filter(|kind| enum_type(context, kind))
            }) {
                Some(Type::Class(class, _)) => context
                    .resolver
                    .index
                    .get(&class)
                    .map(|info| info.enum_constants.is_some())
                    .ok_or(())?,
                Some(_) => false,
                None => return Err(()),
            };
            if !enum_valued {
                return Ok(None);
            }
        }
    }
    if !no_reads(context, switch, name) {
        return Ok(None);
    }
    Ok((target.kind() == "identifier" && context.text(target) == name).then_some((last, declarator)))
}

/// The comments `renderVariableTreeComments` lists: those inside the variable's tree, which for one of several
/// variables declared together runs from the start of the declaration to the end of that variable (the last one's to
/// the `;`).
fn comments(context: &Context, declaration: Node, declarator: Node) -> Vec<String> {
    let last = children(declaration)
        .into_iter()
        .filter(|part| part.kind() == "variable_declarator")
        .last();
    let end = if last.is_some_and(|last| last.id() == declarator.id()) {
        declaration.end_byte()
    } else {
        declarator.end_byte()
    };
    let mut found = Vec::new();
    walk(declaration, |node| {
        if matches!(node.kind(), "line_comment" | "block_comment")
            && node.start_byte() > declaration.start_byte()
            && node.end_byte() <= end
        {
            found.push(context.text(node).to_string());
        }
    });
    found
}

/// The comments, annotations and modifiers of a declaration joined by line breaks, then the type, as the fixes print a
/// variable that moves; `type_text` is the type to print.
pub(super) fn rendered_declaration(context: &Context, declaration: Node, declarator: Node, type_text: &str) -> String {
    let modifiers = children(declaration)
        .into_iter()
        .find(|part| part.kind() == "modifiers");
    let parts = modifiers.map(children).unwrap_or_default();
    let annotations = parts
        .iter()
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
        .map(|part| context.text(*part).to_string());
    let flags: String = parts
        .iter()
        .filter(|part| part.kind() == "final")
        .map(|_| "final ")
        .collect();
    let mut lines = comments(context, declaration, declarator);
    lines.extend(annotations);
    lines.push(flags);
    format!("{}{type_text}", lines.join("\n"))
}

/// The declared type as written, or `var`.
pub(super) fn written_type<'t>(context: &'t Context, declaration: Node) -> Option<&'t str> {
    declaration
        .child_by_field_name("type")
        .map(|written| context.text(written))
}

/// The first part of a statement that is not a comment: the expression of an expression statement or a `return`.
pub(super) fn value_of(statement: Node) -> Option<Node> {
    named_children(statement)
        .into_iter()
        .find(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
}

/// The target and operator of an expression statement that assigns.
pub(super) fn assignment_of<'t>(context: &'t Context, statement: Node<'t>) -> Option<(Node<'t>, &'t str)> {
    let expression = value_of(statement).filter(|expression| {
        statement.kind() == "expression_statement" && expression.kind() == "assignment_expression"
    })?;
    Some((
        expression.child_by_field_name("left")?,
        context.text(expression.child_by_field_name("operator")?).trim(),
    ))
}

/// Whether a statement assigns through a target in parentheses, which the grammar does not read as a target: Error
/// Prone gives such a target no symbol.
pub(super) fn parenthesized_target(context: &Context, statement: Node) -> bool {
    let text = &context.file.text;
    let Some(expression) = value_of(statement).filter(|expression| expression.kind() == "assignment_expression") else {
        return statement.has_error();
    };
    let Some(left) = expression.child_by_field_name("left") else {
        return true;
    };
    statement.has_error() || text[..left.start_byte()].trim_end().ends_with('(')
}
