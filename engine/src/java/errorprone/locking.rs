//! Checks on locks: synchronizing on a field that can change, and `Lock.lock` that is not guarded by a `try`.
use super::Context;
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::flag;
use tree_sitter::Node;

const SYNCHRONIZED: &str = "Synchronizing on non-final fields is not safe: if the field is ever updated, different threads may end up locking on different objects.";
const LAZY_INIT: &str = "com.google.errorprone.annotations.concurrent.LazyInit";

fn stripped(node: Node) -> Node {
    let mut node = node;
    while node.kind() == "parenthesized_expression" {
        match named_children(node)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
        {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// Whether the field's declaration in this file carries `@LazyInit`.
fn lazy_init(context: &Context, declaring: &str, name: &str) -> bool {
    super::lookup::field_declarator(context, context.file.tree.root_node(), declaring, name).is_some_and(
        |(declaration, _)| {
            context
                .resolver
                .annotation_names(declaration)
                .iter()
                .any(|annotation| annotation == LAZY_INIT)
        },
    )
}

pub fn synchronize_on_non_final_field(context: &Context, node: Node) {
    if node.tag() != "synchronized_statement" {
        return;
    }
    let Some(held) = named_children(node)
        .into_iter()
        .find(|part| part.kind() == "parenthesized_expression")
    else {
        return;
    };
    let expression = stripped(held);
    let Some((declaring, field)) = super::lookup::field_of(context, expression) else {
        return;
    };
    if field.flags & (flag::STATIC | flag::FINAL) != 0
        || declaring.name == "java.io.Writer"
        || declaring.name == "java.io.Reader"
    {
        return;
    }
    let local = declaring
        .name
        .split('.')
        .any(|part| part.starts_with(|first: char| first.is_ascii_digit()));
    if local || lazy_init(context, &declaring.name, &field.name) {
        return;
    }
    context.report_fixed("SynchronizeOnNonFinalField", node, held.start_byte(), SYNCHRONIZED, &[]);
}

const LOCK: &str = "java.util.concurrent.locks.Lock#lock(_*)";
const UNLOCK: &str = "java.util.concurrent.locks.Lock#unlock(_*)";

fn is_call(context: &Context, node: Node, name: &str, signature: &str) -> bool {
    node.tag() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|part| context.text(part) == name)
        && node.child_by_field_name("arguments").is_some()
        && context.resolver.matches_sig(node, signature)
}

fn same_source(context: &Context, node: Node, lockee: Node) -> bool {
    node.child_by_field_name("object")
        .is_some_and(|receiver| context.text(receiver) == context.text(lockee))
}

fn is_try(node: Node) -> bool {
    matches!(node.kind(), "try_statement" | "try_with_resources_statement")
}

/// Error Prone's scan of a finally block: `Some(true)` when the first unlock found releases this lock.
fn scan_released(context: &Context, node: Node, lockee: Node) -> Option<bool> {
    match node.kind() {
        "method_invocation" if is_call(context, node, "unlock", UNLOCK) => Some(same_source(context, node, lockee)),
        "block" | "constructor_body" => {
            let mut result: Option<bool> = None;
            for (at, statement) in code_children(node).into_iter().enumerate() {
                let next = scan_released(context, statement, lockee);
                result = if at == 0 {
                    next
                } else if next.is_none() {
                    result
                } else if result.is_none() {
                    None
                } else {
                    Some(next.unwrap_or(false) && result.unwrap_or(false))
                };
            }
            result
        }
        "expression_statement" | "parenthesized_expression" => named_children(node)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
            .and_then(|inner| scan_released(context, inner, lockee)),
        _ => None,
    }
}

fn releases_try(context: &Context, tried: Node, lockee: Node) -> bool {
    let Some(clause) = children(tried).into_iter().find(|part| part.kind() == "finally_clause") else {
        return false;
    };
    let Some(block) = named_children(clause).into_iter().find(|part| part.kind() == "block") else {
        return false;
    };
    scan_released(context, block, lockee).unwrap_or(false)
}

/// A statement that only calls the method on the lock.
fn calls_on(context: &Context, statement: Node, lockee: Node, method: &str, owner: &str) -> bool {
    statement.kind() == "expression_statement"
        && named_children(statement)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
            .is_some_and(|call| is_call(context, call, method, owner) && same_source(context, call, lockee))
}

pub fn lock_not_before_try(context: &Context, node: Node) {
    if !is_call(context, node, "lock", LOCK) {
        return;
    }
    let Some(statement) = parent(node).filter(|holder| holder.kind() == "expression_statement") else {
        return;
    };
    let Some(block) = parent(statement).filter(|holder| matches!(holder.kind(), "block" | "constructor_body")) else {
        return;
    };
    let list = super::lombok_wrapping::cleanup_group(context, &code_children(block), statement);
    let Some(index) = list.iter().position(|part| *part == statement) else {
        return;
    };
    let after = &list[index + 1..];
    if after.first().is_some_and(|next| is_try(*next)) {
        return;
    }
    let Some(lockee) = node.child_by_field_name("object") else {
        return;
    };
    let lock = Lock {
        context,
        statement,
        lockee,
    };
    if let Some((message, fix)) = lock.taken_inside().or_else(|| lock.released_after(after)) {
        let at = node.child_by_field_name("arguments").unwrap_or(node).start_byte();
        let fixes: Vec<Fix> = fix.into_iter().collect();
        context.report_fixed("LockNotBeforeTry", node, at, &message, &fixes);
    }
}

/// A statement that takes a lock.
struct Lock<'a, 'c, 't> {
    context: &'a Context<'c>,
    statement: Node<'t>,
    lockee: Node<'t>,
}

impl Lock<'_, '_, '_> {
    /// The lock is taken inside the `try` that releases it.
    fn taken_inside(&self) -> Option<(String, Option<Fix>)> {
        let is_edge = |up: &Node| is_try(*up) || super::lombok_wrapping::behind_cleanup(self.context, *up);
        let tried = std::iter::successors(Some(self.statement), |up| parent(*up)).find(is_edge)?;
        if !is_try(tried) || !releases_try(self.context, tried, self.lockee) {
            return None;
        }
        let name = self.context.text(self.lockee);
        let message = format!(
            "Prefer obtaining the lock for {name} outside the try block. That way, if #lock throws, the lock is not erroneously released."
        );
        let body = tried.child_by_field_name("body").map_or_default(code_children);
        let fix = (body.first() == Some(&self.statement)).then(|| {
            Fix::replace(self.statement.start_byte(), self.statement.end_byte(), "")
                .insert(tried.start_byte(), self.context.text(self.statement))
        });
        Some((message, fix))
    }

    /// The first of the statements after it that releases the lock, or takes it again.
    fn released_after(&self, after: &[Node]) -> Option<(String, Option<Fix>)> {
        let (context, lockee) = (self.context, self.lockee);
        let name = context.text(lockee);
        let end = self.statement.end_byte();
        for later in after.iter().copied() {
            if is_try(later) && releases_try(context, later, lockee) {
                let first = code_children(later.child_by_field_name("body")?).first()?.start_byte();
                let text = &context.file.text[later.start_byte()..first];
                let fix = Fix::replace(later.start_byte(), first, "").insert(end, text);
                let message = "Prefer locking *immediately* before the try block which releases the lock to avoid the possibility of any intermediate statements throwing.";
                return Some((message.to_string(), Some(fix)));
            }
            if calls_on(context, later, lockee, "lock", LOCK) {
                return Some((format!("Did you forget to release the lock on {name}?"), None));
            }
            if calls_on(context, later, lockee, "unlock", UNLOCK) {
                let fix = Fix::new()
                    .insert(end, "try {")
                    .insert(later.start_byte(), "} finally {")
                    .insert(later.end_byte(), "}");
                let message = format!("Prefer releasing the lock on {name} inside a finally block.");
                return Some((message, Some(fix)));
            }
        }
        None
    }
}
