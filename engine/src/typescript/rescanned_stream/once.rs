//! Whether the handler waits for one answer only, or its bytes are only collected.
use super::adds::Add;
use super::sources::{Sources, argument, method};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const REMOVES: [&str; 2] = ["off", "removeListener"];
const CLOSES: [&str; 3] = ["destroy", "kill", "abort"];

fn removes(sources: &Sources, call: &CallExpression, handler: NodeId) -> bool {
    method(call).is_some_and(|(name, _)| REMOVES.contains(&name))
        && call
            .arguments
            .get(1)
            .and_then(|passed| passed.as_expression())
            .and_then(|passed| sources.function_of(passed))
            == Some(handler)
}

/// Whether the handler takes itself off, itself or through a function that it calls.
fn takes_itself_off(sources: &Sources, handler: NodeId, body: Span, depth: usize) -> bool {
    sources.nodes.within(body).any(|(_, kind)| {
        let AstKind::CallExpression(call) = kind else { return false };
        removes(sources, call, handler)
            || depth == 0
                && sources
                    .function_of(&call.callee)
                    .is_some_and(|called| takes_itself_off(sources, handler, sources.kind(called).span(), depth + 1))
    })
}

/// The names that the handler leaves on: `if (done) return;`.
fn flags<'b>(sources: &Sources<'b>, handler: NodeId) -> Vec<&'b str> {
    let body = match sources.kind(handler) {
        AstKind::Function(function) => function.body.as_deref(),
        AstKind::ArrowFunctionExpression(arrow) => arrow.body.as_function_body(),
        _ => None,
    };
    let statements = body.into_iter().flat_map(|body| &body.statements);
    let tested = statements.filter_map(|statement| {
        let Statement::IfStatement(branch) = statement else { return None };
        let test = branch.test.get_inner_expression();
        let named = matches!(test, Expression::Identifier(_) | Expression::StaticMemberExpression(_));
        let leaves =
            sources.nodes.within(branch.consequent.span()).any(|(_, kind)| matches!(kind, AstKind::ReturnStatement(_)));
        (named && leaves).then(|| sources.nodes.text(test.span()))
    });
    tested.collect()
}

/// Whether a block closes or fails, so that setting a flag in it is about an error.
fn fails(sources: &Sources, id: NodeId) -> bool {
    let nodes = sources.nodes.semantic.nodes();
    let in_catch = nodes.ancestor_ids(id).any(|above| matches!(nodes.kind(above), AstKind::CatchClause(_)));
    let block = nodes.ancestor_ids(id).find(|above| matches!(nodes.kind(*above), AstKind::BlockStatement(_)));
    in_catch
        || block.is_some_and(|block| {
            sources.nodes.within(nodes.kind(block).span()).any(|(_, kind)| match kind {
                AstKind::ThrowStatement(_) => true,
                AstKind::CallExpression(call) => method(call).is_some_and(|(name, _)| CLOSES.contains(&name)),
                _ => false,
            })
        })
}

/// Whether the handler stops after an answer: it leaves on a flag that it sets once it has read one.
fn settles(sources: &Sources, handler: NodeId) -> bool {
    let flags = flags(sources, handler);
    sources.nodes.within(sources.kind(handler).span()).any(|(id, kind)| {
        let AstKind::AssignmentExpression(set) = kind else { return false };
        matches!(set.right.get_inner_expression(), Expression::BooleanLiteral(literal) if literal.value)
            && flags.contains(&sources.nodes.text(set.left.span()))
            && !fails(sources, id)
    })
}

pub fn waits_for_one(sources: &Sources, add: &Add) -> bool {
    let Some(handler) = sources.function_around(add.id) else { return false };
    let once = sources.index.listeners.get(&handler).is_some_and(|found| found.iter().all(|listener| listener.once));
    once || takes_itself_off(sources, handler, sources.kind(handler).span(), 0) || settles(sources, handler)
}

const MANY: [&str; 4] = ["split", "forEach", "map", "matchAll"];

/// Whether the handler takes one line and drops what follows it: it empties the kept text, nothing in it goes round,
/// and no function that it calls reads that text.
pub fn takes_one_line(sources: &Sources, add: &Add) -> bool {
    let Some(handler) = sources.function_around(add.id) else { return false };
    let body = sources.kind(handler).span();
    let empties = sources.index.assignments.iter().any(|set| {
        body.contains_inclusive(set.span)
            && sources.nodes.text(set.left.span()) == add.name
            && matches!(set.right.get_inner_expression(), Expression::StringLiteral(text) if text.value == "")
    });
    empties
        && !sources.nodes.within(body).any(|(_, kind)| match kind {
            AstKind::WhileStatement(_) | AstKind::DoWhileStatement(_) | AstKind::ForStatement(_) => true,
            AstKind::ForOfStatement(_) | AstKind::ForInStatement(_) => true,
            AstKind::CallExpression(call) => {
                method(call).is_some_and(|(name, _)| MANY.contains(&name))
                    || sources.function_of(&call.callee).is_some_and(|called| {
                        called == handler || sources.nodes.text(sources.kind(called).span()).contains(&add.name)
                    })
            }
            _ => false,
        })
}

/// Bytes that nothing cuts, resets or takes a part of are only collected.
pub fn is_only_collected(sources: &Sources, add: &Add) -> bool {
    let cut = sources
        .index
        .assignments
        .iter()
        .any(|set| set.span.start != add.at && sources.nodes.text(set.left.span()) == add.name);
    let read = sources.index.calls.iter().copied().any(|call| {
        method(call).is_some_and(|(name, object)| {
            matches!(name, "slice" | "subarray" | "copy" | "toString")
                && sources.place(object).as_ref() == Some(&add.place)
        }) || argument(call, 0).is_some_and(|passed| {
            method(call).is_some_and(|(name, _)| name == "parse") && sources.is_whole(passed, &add.place)
        })
    });
    !cut && !read
}
