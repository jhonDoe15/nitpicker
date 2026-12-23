//! `filtered-lists.mts`: which of two lists paired by position was filtered on one side only.
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const KEEPING_STEPS: &[&str] = &["map", "slice", "toReversed", "toSorted"];
const RESIZING_STEPS: &[&str] = &["pop", "push", "shift", "splice", "unshift"];
const LEAVING: &[&str] = &["BreakStatement", "ContinueStatement", "ReturnStatement", "ThrowStatement"];

fn source_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Node<'s> {
    let value = plain(node);
    if !value.is("Identifier") {
        return value;
    }
    let declarator = first_def(scopes, value).map(|definition| definition.node).filter(|declarator| is_const_declarator(*declarator));
    declarator.and_then(|declarator| declarator.node("init")).map_or(value, plain)
}

fn filter_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let mut value = source_of(scopes, node);
    loop {
        if !value.is("CallExpression") {
            return None;
        }
        let member = called_member(value)?;
        let name = member_name(member);
        if name.as_deref() == Some("filter") {
            return Some(value);
        }
        if !KEEPING_STEPS.contains(&name.unwrap_or_default().as_str()) {
            return None;
        }
        value = source_of(scopes, member.node("object")?);
    }
}

fn initializer_reads(scopes: &Scopes, node: Node, other: Node) -> bool {
    let value = plain(node);
    let name = plain(other);
    if !value.is("Identifier") || !name.is("Identifier") {
        return false;
    }
    let wanted = name.name();
    let declarator = first_def(scopes, value).map(|definition| definition.node).filter(|declarator| declarator.is("VariableDeclarator"));
    declarator.and_then(|declarator| declarator.node("init")).is_some_and(|init| {
        some_node(init, &mut |child| child.is("Identifier") && child.name() == wanted)
    })
}

fn filter_text(text: &str, call: Node) -> String {
    let parts: Vec<String> =
        call.nodes("arguments").into_iter().map(|argument| text_of(text, argument).chars().filter(|char| !is_js_space(*char)).collect()).collect();
    parts.join(",")
}

/// The characters `\s` matches in a JS regular expression with the `u` flag.
fn is_js_space(char: char) -> bool {
    (char.is_whitespace() && char != '\u{85}') || char == '\u{feff}'
}

fn leaves(statement: Node) -> bool {
    let last = if statement.is("BlockStatement") { statement.nodes("body").last().copied() } else { Some(statement) };
    last.is_some_and(|last| LEAVING.contains(&last.kind()))
}

fn list_of(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    let name = plain(node);
    if name.is("Identifier") { variable_of(scopes, name) } else { None }
}

fn measured(scopes: &Scopes, side: Node) -> Option<SymbolId> {
    let value = plain(side);
    let length = value.is("MemberExpression") && member_name(value).as_deref() == Some("length");
    let object = value.node("object").filter(|object| length && object.is("Identifier"))?;
    variable_of(scopes, object)
}

fn lengths_differ(scopes: &Scopes, test: Node, lists: [SymbolId; 2]) -> bool {
    let (Some(left), Some(right)) = (test.node("left"), test.node("right")) else { return false };
    let operator = test.text("operator");
    if test.is("LogicalExpression") {
        return operator.as_deref() == Some("||") && (lengths_differ(scopes, left, lists) || lengths_differ(scopes, right, lists));
    }
    if !test.is("BinaryExpression") || !matches!(operator.as_deref(), Some("!=" | "!==")) {
        return false;
    }
    let found = (measured(scopes, left), measured(scopes, right));
    found == (Some(lists[0]), Some(lists[1])) || found == (Some(lists[1]), Some(lists[0]))
}

/// The statements before `node` in its block and in every block around it.
fn statements_before(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut at = node;
    while let Some(parent) = at.parent() {
        let siblings = match parent.kind() {
            "BlockStatement" | "Program" => parent.nodes("body"),
            "SwitchCase" => parent.nodes("consequent"),
            _ => Vec::new(),
        };
        let before = siblings.iter().position(|sibling| *sibling == at).unwrap_or(0);
        found.extend(siblings.into_iter().take(before));
        at = parent;
    }
    found
}

fn resizes(identifier: Node) -> bool {
    let object_of = |member: &Node| member.is("MemberExpression") && member.node("object") == Some(identifier);
    let Some(member) = identifier.parent().filter(object_of) else { return false };
    let Some(name) = member_name(member) else { return false };
    member.parent().is_some_and(|user| {
        let called = user.is("CallExpression") && RESIZING_STEPS.contains(&name.as_str());
        called || name == "length" && user.is("AssignmentExpression") && user.node("left") == Some(member)
    })
}

fn changed_within(scopes: &Scopes, lists: [SymbolId; 2], from: u32, to: u32) -> bool {
    lists.iter().flat_map(|list| scopes.references(*list)).any(|reference| {
        let start = reference.identifier.start();
        start >= from && start < to && (reference.write || resizes(reference.identifier))
    })
}

/// `lengthsChecked`: whether an earlier `if (a.length !== b.length)` leaves, and neither list changed since.
fn lengths_checked(scopes: &Scopes, first: Node, second: Node, at: Node) -> bool {
    let (Some(left), Some(right)) = (list_of(scopes, first), list_of(scopes, second)) else { return false };
    statements_before(at).into_iter().any(|statement| {
        let (Some(test), Some(then)) = (statement.node("test"), statement.node("consequent")) else { return false };
        statement.is("IfStatement")
            && leaves(then)
            && lengths_differ(scopes, test, [left, right])
            && !changed_within(scopes, [left, right], statement.end(), at.end())
    })
}

/// `filteredOneSide`: the list filtered on one side only, or filtered another way.
pub fn filtered_one_side<'s>(scopes: &Scopes<'_, 's>, text: &str, first: Node<'s>, second: Node<'s>, at: Node<'s>) -> Option<Node<'s>> {
    if initializer_reads(scopes, first, second) || initializer_reads(scopes, second, first) || lengths_checked(scopes, first, second, at) {
        return None;
    }
    let first_filter = filter_of(scopes, first);
    let second_filter = filter_of(scopes, second);
    let Some(first_filter) = first_filter else { return second_filter.map(|_| second) };
    let Some(second_filter) = second_filter else { return Some(first) };
    let same = first_filter == second_filter || filter_text(text, first_filter) == filter_text(text, second_filter);
    if same { None } else { Some(first) }
}

fn is_table_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_uppercase()) && chars.all(|char| char.is_ascii_uppercase() || char.is_ascii_digit() || char == '_')
}

/// `isFixedTable`: an upper-case constant name or a literal list.
pub fn is_fixed_table(scopes: &Scopes, node: Node) -> bool {
    let value = plain(node);
    (value.is("Identifier") && is_table_name(&value.name().unwrap_or_default())) || source_of(scopes, value).is("ArrayExpression")
}
