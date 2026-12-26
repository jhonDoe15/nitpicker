//! `no-whole-list-json-text`: a list that grows with the input turned into one JSON or text string to be written, or
//! read back whole from a file. Ported from `no-whole-list-json-text.mts`.
use super::{is_list_word, is_unbounded_list, references_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-whole-list-json-text";
const FIX: &str = "Write the list one element per line (JSON Lines) or in batches, and read it back line by line.";
const DATA_SECOND: &[&str] = &[
    "writeFileSync",
    "writeFile",
    "appendFileSync",
    "appendFile",
    "writeSync",
];
const READS: &[&str] = &["readFileSync", "readFile"];

fn whole_write() -> String {
    format!(
        "This turns a list that grows with the input into one string before it is written. A string holds at most \
         about 512 million \
         characters, so the call throws \"Invalid string length\" and the output is lost exactly when it is largest; \
         below that the process holds the whole text next to the objects. {FIX}"
    )
}

fn whole_read() -> String {
    format!(
        "This reads a file whole and parses it in one piece to get a list that grows with the input. The process holds \
         the whole text next \
         to the parsed objects, and a file past about 512 million characters cannot be read into one string at all. \
         {FIX}"
    )
}

/// `isNamedMember`.
pub fn is_named_member(callee: Option<Node>, owner: &str, name: &str) -> bool {
    callee.is_some_and(|callee| {
        callee.is("MemberExpression")
            && !callee.flag("computed")
            && callee
                .node("object")
                .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some(owner))
            && callee
                .node("property")
                .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some(name))
    })
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    name_of(if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    })
}

fn data_argument(call: Node) -> Option<Node> {
    let arguments = call.nodes("arguments");
    let name = callee_name(call).unwrap_or_default();
    if DATA_SECOND.contains(&name.as_str()) {
        return arguments.get(1).copied();
    }
    let member = call.node("callee").is_some_and(|callee| callee.is("MemberExpression"));
    if name == "write" && member {
        arguments.first().copied()
    } else {
        None
    }
}

fn resolved<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Node<'s> {
    resolve_constant(scopes, Some(node)).unwrap_or(node)
}

fn pieces<'s>(scopes: &Scopes<'_, 's>, data: Node<'s>) -> Vec<Node<'s>> {
    let value = resolved(scopes, data);
    let parts = if value.is("TemplateLiteral") {
        value.nodes("expressions")
    } else {
        operands_of(value, "+")
    };
    parts.into_iter().map(|part| resolved(scopes, part)).collect()
}

fn is_whole_text<'s>(scopes: &Scopes<'_, 's>, piece: Node<'s>) -> bool {
    if !piece.is("CallExpression") {
        return false;
    }
    let callee = piece.node("callee");
    if is_named_member(callee, "JSON", "stringify") {
        return piece
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .is_some_and(|first| is_unbounded_list(scopes, first));
    }
    callee.is_some_and(|callee| {
        callee.is("MemberExpression")
            && name_of(callee.node("property")).as_deref() == Some("join")
            && callee
                .node("object")
                .is_some_and(|object| is_unbounded_list(scopes, object))
    })
}

fn read_of(node: Node) -> Node {
    let mut current = node;
    loop {
        let inner = if current.is("AwaitExpression") {
            current.node("argument")
        } else {
            current.node("expression").filter(|_| current.is("TSAsExpression"))
        };
        match inner {
            Some(inner) => current = inner,
            None => return current,
        }
    }
}

fn is_file_read(node: Option<Node>) -> bool {
    let Some(read) = node.map(read_of).filter(|read| read.is("CallExpression")) else {
        return false;
    };
    READS.contains(&callee_name(read).unwrap_or_default().as_str())
}

fn reads_list<'s>(scopes: &Scopes<'_, 's>, parse: Node<'s>) -> bool {
    let Some(parent) = parse.parent() else { return false };
    if parent.is("MemberExpression") && parent.node("object") == Some(parse) {
        return is_list_word(name_of(parent.node("property")).as_deref());
    }
    if !parent.is("VariableDeclarator") {
        return false;
    }
    let Some(id) = parent.node("id") else { return false };
    if id.is("ObjectPattern") {
        return id
            .nodes("properties")
            .into_iter()
            .any(|property| property.is("Property") && is_list_word(name_of(property.node("key")).as_deref()));
    }
    if !id.is("Identifier") {
        return false;
    }
    references_of(scopes, id).iter().any(|reference| {
        let member = reference
            .identifier
            .parent()
            .filter(|member| member.is("MemberExpression"));
        member.is_some_and(|member| {
            member.node("object") == Some(reference.identifier)
                && is_list_word(name_of(member.node("property")).as_deref())
        })
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        if is_named_member(node.node("callee"), "JSON", "parse") {
            if is_file_read(node.list("arguments").first().copied().flatten()) && reads_list(scopes, node) {
                found.push((node, whole_read()));
            }
            continue;
        }
        if let Some(data) = data_argument(node).filter(|data| {
            pieces(scopes, *data)
                .into_iter()
                .any(|piece| is_whole_text(scopes, piece))
        }) {
            found.push((data, whole_write()));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
