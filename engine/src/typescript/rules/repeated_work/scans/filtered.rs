//! `filtered-lists.mts`: which of two lists paired by position was filtered on one side only.
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const KEEPING_STEPS: &[&str] = &["map", "slice", "toReversed", "toSorted"];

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

/// `filteredOneSide`: the list filtered on one side only, or filtered another way.
pub fn filtered_one_side<'s>(scopes: &Scopes<'_, 's>, text: &str, first: Node<'s>, second: Node<'s>) -> Option<Node<'s>> {
    if initializer_reads(scopes, first, second) || initializer_reads(scopes, second, first) {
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

fn is_exit(statement: Node) -> bool {
    let last = if statement.is("BlockStatement") { statement.nodes("body").last().copied() } else { Some(statement) };
    last.is_some_and(|last| last.is("ReturnStatement") || last.is("ThrowStatement"))
}

fn rules_out_shorter(text: &str, statement: Node, items: &str, pool: &str) -> bool {
    if !statement.is("IfStatement") || !statement.node("consequent").is_some_and(is_exit) {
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
