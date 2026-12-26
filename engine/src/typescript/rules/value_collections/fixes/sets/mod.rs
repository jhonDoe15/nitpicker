//! A `const` empty array with an element type becomes a `Set`, its guarded `push` calls `add`, its `includes` tests
//! `has`, its `length` `size` and its final return a copy. A strict test (`some` or `indexOf`) needs the element type
//! to exclude `NaN`.
mod guards;
mod membership;

use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::outer_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_closed_after, is_declared, text_of};
use crate::typescript::rules::support::nodes::{enclosing_function, unparenthesized_type};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::values::shapes::name_extent;
use crate::typescript::rules::value_collections::costly_forms::lookup::read_only::is_assignment_target;
use crate::typescript::rules::value_collections::costly_forms::runs::{eslint_references, method_call_on};
use guards::is_guarded_push;
use membership::{Membership, membership_of};

const SAFE_PARENTS: &[&str] = &[
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ConditionalExpression",
    "LogicalExpression",
    "UnaryExpression",
    "ReturnStatement",
    "ExpressionStatement",
    "VariableDeclarator",
    "ArrowFunctionExpression",
    "CallExpression",
    "ArrayExpression",
];

/// One replacement, and whether it compares strictly.
struct Change {
    start: u32,
    end: u32,
    text: String,
    strict: bool,
}

impl Change {
    fn of(node: Node, text: String, strict: bool) -> Change {
        Change {
            start: node.start(),
            end: node.end(),
            text,
            strict,
        }
    }
}

fn element_type_text<'a>(context: &Context<'a, '_>, id: Node) -> Option<&'a str> {
    let annotation = unparenthesized_type(
        id.node("typeAnnotation")
            .and_then(|annotation| annotation.node("typeAnnotation"))?,
    );
    if annotation.is("TSArrayType") {
        return annotation
            .node("elementType")
            .map(|element| text_of(context, unparenthesized_type(element)));
    }
    let array = annotation.is("TSTypeReference")
        && annotation
            .node("typeName")
            .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("Array"));
    let parameters = annotation
        .node("typeArguments")
        .map_or_default(|arguments| arguments.nodes("params"));
    match parameters.as_slice() {
        [only] if array => Some(text_of(context, unparenthesized_type(*only))),
        _ => None,
    }
}

/// `needsParentheses`: a `!` before the node would bind to less than the node, unless parentheses already hold it.
fn needs_parentheses(context: &Context, node: Node) -> bool {
    if node.parent().is_none_or(|parent| SAFE_PARENTS.contains(&parent.kind())) {
        return false;
    }
    let before = super::char_before(context, node.start());
    let after = super::token_after(context, node.end()).and_then(|at| context.file.text[at as usize..].chars().next());
    before != Some('(') || after != Some(')')
}

fn membership_change(context: &Context, name: &str, membership: &Membership) -> Change {
    let call = format!("{name}.has({})", text_of(context, membership.element));
    let text = if membership.present {
        call
    } else if needs_parentheses(context, membership.replaced) {
        format!("(!{call})")
    } else {
        format!("!{call}")
    };
    Change::of(membership.replaced, text, membership.strict)
}

fn method_change(context: &Context, name: &str, reference: Node, references: &[Node]) -> Option<Change> {
    let method = method_call_on(reference);
    if let Some(call) = method
        .as_ref()
        .filter(|method| method.name.as_deref() == Some("push"))
        .and_then(|method| method.call)
    {
        let callee = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
        let guarded = call.list("arguments").len() == 1 && is_guarded_push(context, call, references);
        let property = callee.node("property").filter(|_| guarded)?;
        return Some(Change::of(property, "add".to_string(), false));
    }
    if let Some(membership) = membership_of(reference) {
        return Some(membership_change(context, name, &membership));
    }
    let member = method
        .filter(|method| method.name.as_deref() == Some("length"))
        .and_then(|method| method.member)?;
    let property = member
        .node("property")
        .filter(|_| !member.flag("computed") && !is_assignment_target(member))?;
    Some(Change::of(property, "size".to_string(), false))
}

fn is_final_return(declarator: Node, reference: Node, references: &[Node]) -> bool {
    let owner = enclosing_function(declarator);
    let guarded = reference
        .ancestors()
        .take_while(|ancestor| Some(*ancestor) != owner)
        .any(|ancestor| ancestor.is("TryStatement") && ancestor.node("finalizer").is_some());
    !guarded && references.iter().all(|other| enclosing_function(*other) == owner)
}

/// `plainEdit`: `None` declines the fix, `Some(None)` needs no change.
fn plain_change(declarator: Node, reference: Node, references: &[Node]) -> Option<Option<Change>> {
    let parent = reference.parent()?;
    if parent.is("ForOfStatement") && parent.node("right") == Some(reference) {
        return Some(None);
    }
    if parent.is("SpreadElement") && parent.parent().is_some_and(|array| array.is("ArrayExpression")) {
        return Some(None);
    }
    let same_function = enclosing_function(reference) == enclosing_function(declarator);
    let returned = parent.is("ReturnStatement") && same_function && is_final_return(declarator, reference, references);
    let name = reference.name()?;
    returned.then(|| Some(Change::of(reference, format!("[...{name}]"), false)))
}

fn changes_of(context: &Context, declarator: Node, name: &str, references: &[Node]) -> Option<Vec<Change>> {
    let mut changes = Vec::new();
    for reference in references {
        if outer_of(*reference) != *reference {
            return None;
        }
        match method_change(context, name, *reference, references) {
            Some(change) => changes.push(change),
            None => changes.extend(plain_change(declarator, *reference, references)?),
        }
    }
    Some(changes)
}

fn overlap(changes: &[Change]) -> bool {
    let mut ranges: Vec<(u32, u32)> = changes.iter().map(|change| (change.start, change.end)).collect();
    ranges.sort_by_key(|range| range.0);
    ranges.windows(2).any(|pair| pair[0].1 > pair[1].0)
}

/// The array's references other than its declaration, as typescript-eslint lists them.
fn references_of<'v>(scopes: &Scopes<'_, 'v>, id: Node<'v>) -> Option<Vec<Node<'v>>> {
    let symbol = variable_of(scopes, id)?;
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let references = eslint_references(scopes, symbol);
    Some(
        references
            .into_iter()
            .map(|reference| reference.identifier)
            .filter(|identifier| !names.contains(identifier) && identifier.is("Identifier"))
            .collect(),
    )
}

/// `setFix`: the edits of the `useSet` suggestion for the array the declarator declares.
pub fn set_fix(context: &Context, declarator: Node) -> Option<Vec<Edit>> {
    let (_, scopes) = context.estree?;
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let init = declarator
        .node("init")
        .filter(|init| init.is("ArrayExpression") && init.list("elements").is_empty())?;
    let declaration = declarator.parent()?;
    if declaration.text("kind").as_deref() != Some("const")
        || declaration.flag("declare")
        || is_closed_after(context, init)
        || is_declared(scopes, declarator, "Set")
    {
        return None;
    }
    let element = element_type_text(context, id)?;
    let name = id.name()?.into_owned();
    let references = references_of(scopes, id)?;
    let mut changes = changes_of(context, declarator, &name, &references)?;
    changes.insert(
        0,
        Change {
            start: id.start(),
            end: init.end(),
            text: format!("{name} = new Set<{element}>()"),
            strict: false,
        },
    );
    let commented = changes
        .iter()
        .any(|change| has_comment_in(context, change.start, change.end));
    if overlap(&changes[1..]) || commented {
        return None;
    }
    let strict = changes.iter().any(|change| change.strict);
    if strict && !scopes.ask(|types| types.items_exclude_nan(name_extent(id))) {
        return None;
    }
    Some(
        changes
            .into_iter()
            .map(|change| Edit::replace(change.start, change.end, change.text))
            .collect(),
    )
}
