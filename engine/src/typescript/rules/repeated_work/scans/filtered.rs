//! `filtered-lists.mts`: which of two lists paired by position was filtered on one side only.
use super::pairing::callee_name_of;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

const KEEPING_STEPS: &[&str] = &["map", "slice", "toReversed", "toSorted"];
const READING_STEPS: &str = "at concat entries every filter find findIndex flatMap forEach includes indexOf join keys map \
                             reduce slice some toReversed toSorted values";
const WRAPPERS: &[&str] = &["TSAsExpression", "TSNonNullExpression", "TSSatisfiesExpression"];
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
            "BlockStatement" | "Program" | "StaticBlock" | "TSModuleBlock" => parent.nodes("body"),
            "SwitchCase" => parent.nodes("consequent"),
            _ => Vec::new(),
        };
        let before = siblings.iter().position(|sibling| *sibling == at).unwrap_or(0);
        found.extend(siblings.into_iter().take(before));
        at = parent;
    }
    found
}

fn written(member: Node) -> bool {
    member.parent().is_some_and(|user| {
        let assigned = user.is("AssignmentExpression") && user.node("left") == Some(member);
        assigned || user.is("UpdateExpression") || user.is("UnaryExpression") && user.text("operator").as_deref() == Some("delete")
    })
}

fn reads_member(member: Node) -> bool {
    if written(member) {
        return false;
    }
    let by_key = member.node("property").is_some_and(|property| property.is("Literal") && matches!(property.get("value"), Value::Text(..)));
    if member.flag("computed") && !by_key {
        return true;
    }
    let name = member_name(member).unwrap_or_default();
    let called = member.parent().is_some_and(|user| user.is("CallExpression") && user.node("callee") == Some(member));
    if called { READING_STEPS.split_whitespace().any(|step| step == name) } else { name == "length" }
}

fn only_reads(node: Node) -> bool {
    let Some(user) = node.parent() else { return false };
    match user.kind() {
        "MemberExpression" => user.node("object") == Some(node) && reads_member(user),
        "CallExpression" => user.node("callee").and_then(callee_name_of).as_deref() == Some("zip"),
        "ForOfStatement" => user.node("right") == Some(node),
        "ReturnStatement" | "SpreadElement" => true,
        kind => WRAPPERS.contains(&kind) && only_reads(user),
    }
}

fn function_around(node: Node) -> Option<Node> {
    std::iter::successors(node.parent(), |at| at.parent()).find(|at| is_function(*at))
}

/// `mayChange`: whether a use of either list, after the check or in another function, does more than read it.
fn may_change(scopes: &Scopes, lists: [SymbolId; 2], check: Node) -> bool {
    let home = function_around(check);
    lists.iter().flat_map(|list| scopes.references(*list)).any(|reference| {
        let identifier = reference.identifier;
        let elsewhere = identifier.start() >= check.end() || function_around(identifier) != home;
        elsewhere && (reference.write || !only_reads(identifier))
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
            && !may_change(scopes, [left, right], statement)
    })
}

/// `filteredOneSide`: the list filtered on one side only, or filtered another way.
pub fn filtered_one_side<'s>(scopes: &Scopes<'_, 's>, text: &str, first: Node<'s>, second: Node<'s>, at: Node<'s>) -> Option<Node<'s>> {
    if initializer_reads(scopes, first, second) || initializer_reads(scopes, second, first) {
        return None;
    }
    let first_filter = filter_of(scopes, first);
    let second_filter = filter_of(scopes, second);
    if (first_filter.is_none() || second_filter.is_none()) && lengths_checked(scopes, first, second, at) {
        return None;
    }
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

fn rules_out_shorter(text: &str, statement: Node, items: &str, pool: &str) -> bool {
    if !statement.is("IfStatement") || !statement.node("consequent").is_some_and(leaves) {
        return false;
    }
    let Some(test) = statement.node("test").filter(|test| test.is("BinaryExpression")) else { return false };
    let (Some(left), Some(right)) = (test.node("left"), test.node("right")) else { return false };
    let (longer, shorter) = match test.text("operator").as_deref() {
        Some(">") => (left, right),
        Some("<") => (right, left),
        _ => return false,
    };
    text_of(text, longer) == format!("{items}.length") && text_of(text, shorter) == format!("{pool}.length")
}

/// `isDealtFromPool`: a filtered constant pool that an earlier exit proves is as long as the list paired with it.
pub fn is_dealt_from_pool<'s>(scopes: &Scopes<'_, 's>, text: &str, items: Node<'s>, pool: Node<'s>) -> bool {
    let Some(member) = filter_of(scopes, pool).and_then(called_member) else { return false };
    if !member.node("object").is_some_and(|object| is_fixed_table(scopes, object)) {
        return false;
    }
    if is_fixed_table(scopes, items) || filter_of(scopes, items).is_some() {
        return false;
    }
    let (items_text, pool_text) = (text_of(text, items), text_of(text, pool));
    items.ancestors().filter(|ancestor| ancestor.is("BlockStatement")).any(|block| {
        block
            .nodes("body")
            .into_iter()
            .filter(|statement| statement.end() <= items.start())
            .any(|statement| rules_out_shorter(text, statement, items_text, pool_text))
    })
}
