use super::super::super::dumb::numbers::values;
use super::super::super::taint::lines;
use super::{Context, arguments, place};
use crate::engine::source::parent;
use std::collections::HashSet;
use tree_sitter::Node;

pub const RESULT: &str = "SQL_BAD_RESULTSET_ACCESS";
pub const PARAMETER: &str = "SQL_BAD_PREPARED_STATEMENT_ACCESS";

fn indexed(suffix: &str) -> bool {
    matches!(
        suffix,
        "Array"
            | "AsciiStream"
            | "BigDecimal"
            | "BinaryStream"
            | "Blob"
            | "Boolean"
            | "Byte"
            | "Bytes"
            | "CharacterStream"
            | "Clob"
            | "Date"
            | "Double"
            | "Float"
            | "Int"
            | "Long"
            | "Object"
            | "Ref"
            | "RowId"
            | "Short"
            | "String"
            | "Time"
            | "Timestamp"
            | "UnicodeStream"
            | "URL"
    )
}

fn starts_at_zero(context: &Context, index: Node) -> bool {
    if !values::local(context, index) {
        return false;
    }
    let stores = values::stores(context, index, context.text(index));
    if let [initial, update] = stores.as_slice() {
        return update.kind() == "update_expression"
            && update.start_byte() > index.end_byte()
            && initial
                .child_by_field_name("value")
                .and_then(|value| values::whole(context, value))
                == Some(0);
    }
    let [update] = stores.as_slice() else { return false };
    let Some(loop_node) = parent(*update).filter(|node| node.kind() == "for_statement") else {
        return false;
    };
    if loop_node.child_by_field_name("update") != Some(*update) {
        return false;
    }
    let Some(init) = loop_node.child_by_field_name("init") else {
        return false;
    };
    let name = context.text(index);
    crate::engine::source::named_children(init).into_iter().any(|item| {
        item.child_by_field_name("name")
            .is_some_and(|key| context.text(key) == name)
            && item
                .child_by_field_name("value")
                .and_then(|value| values::whole(context, value))
                == Some(0)
    })
}

fn access(context: &Context, node: Node) -> Option<(&'static str, &'static str, u8)> {
    let name = context.text(node.child_by_field_name("name")?);
    let (owner, pattern, target, suffix) = if let Some(suffix) = name.strip_prefix("set") {
        (
            "java.sql.PreparedStatement",
            PARAMETER,
            "prepared statement parameter",
            suffix,
        )
    } else {
        let suffix = name.strip_prefix("get").or_else(|| name.strip_prefix("update"))?;
        ("java.sql.ResultSet", RESULT, "result set field", suffix)
    };
    if !indexed(suffix) {
        return None;
    }
    let mut index = *arguments(node).first()?;
    if index.kind() == "update_expression" && index.child(0).is_some_and(|part| part.kind() == "identifier") {
        index = index.child(0)?;
    }
    let priority = if values::whole(context, index) == Some(0) {
        1
    } else if starts_at_zero(context, index) {
        2
    } else {
        return None;
    };
    let receiver = node.child_by_field_name("object")?;
    (context.resolver.type_of(receiver)?.name() == owner).then_some((pattern, target, priority))
}

pub fn check(context: &Context, node: Node, label: &str, seen: &mut HashSet<(&'static str, usize)>) {
    if let Some((pattern, target, priority)) = access(context, node) {
        let line = lines::line(context, node);
        if !seen.insert((pattern, line)) {
            return;
        }
        let message = format!("{label} attempts to access a {target} with index 0");
        context.report_listed(
            pattern,
            node,
            line,
            message,
            place::function(label),
            priority,
            vec![label.to_owned()],
        );
    }
}
