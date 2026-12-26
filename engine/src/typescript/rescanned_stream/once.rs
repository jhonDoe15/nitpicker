//! Whether the handler waits for one answer only, or its bytes are only collected.
use super::adds::Add;
use super::sources::{Sources, argument, method};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

const REMOVES: [&str; 2] = ["off", "removeListener"];
const CLOSES: [&str; 3] = ["destroy", "kill", "abort"];
const ENDS: [&str; 5] = ["destroy", "kill", "abort", "end", "close"];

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
    sources.nodes.within(body).any(|(id, kind)| {
        let AstKind::CallExpression(call) = kind else {
            return false;
        };
        let takes = removes(sources, call, handler)
            || depth == 0
                && sources
                    .function_of(&call.callee)
                    .is_some_and(|called| takes_itself_off(sources, handler, sources.kind(called).span(), depth + 1));
        takes && !fails(sources, id, body)
    })
}

/// The body of a function, when it is a block.
fn statements<'b>(sources: &Sources<'b>, handler: NodeId) -> &'b [Statement<'b>] {
    let body = match sources.kind(handler) {
        AstKind::Function(function) => function.body.as_deref(),
        AstKind::ArrowFunctionExpression(arrow) => arrow.body.as_function_body(),
        _ => None,
    };
    body.map_or(&[], |body| &body.statements)
}

/// The names that the handler leaves on, each with the value it has then: `if (done) return;` or `if (!open) return;`.
fn flags<'b>(sources: &Sources<'b>, handler: NodeId) -> Vec<(&'b str, bool)> {
    let tested = statements(sources, handler).iter().filter_map(|statement| {
        let Statement::IfStatement(branch) = statement else {
            return None;
        };
        let (test, leaves_on) = match branch.test.get_inner_expression() {
            Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => (&not.argument, false),
            test => (test, true),
        };
        let test = test.get_inner_expression();
        let named = matches!(test, Expression::Identifier(_) | Expression::StaticMemberExpression(_));
        let leaves = sources
            .nodes
            .within(branch.consequent.span())
            .any(|(_, kind)| matches!(kind, AstKind::ReturnStatement(_)));
        (named && leaves).then(|| (sources.nodes.text(test.span()), leaves_on))
    });
    tested.collect()
}

/// Whether a block parses a message, or hands on what was parsed from one: then closing there ends the answer.
fn answers(sources: &Sources, block: Span) -> bool {
    let parses = |span: Span| {
        sources
            .nodes
            .within(span)
            .any(|(_, kind)| matches!(kind, AstKind::CallExpression(call) if sources.is_json_parse(call)))
    };
    let parsed = |span: Span| {
        sources.nodes.within(span).any(|(_, kind)| {
            let AstKind::IdentifierReference(name) = kind else {
                return false;
            };
            sources.nodes.initializer(name).is_some_and(|made| parses(made.span()))
        })
    };
    parses(block)
        || sources.nodes.within(block).any(|(_, kind)| {
            matches!(kind, AstKind::CallExpression(call) if call.arguments.iter().any(|passed| parsed(passed.span())))
        })
}

/// Whether a block fails, or closes without an answer, so that setting a flag in it is about an error.
fn fails(sources: &Sources, id: NodeId, body: Span) -> bool {
    let nodes = sources.nodes.semantic.nodes();
    let inside = || {
        nodes
            .ancestor_ids(id)
            .take_while(|above| body.contains_inclusive(nodes.kind(*above).span()))
    };
    let in_catch = inside().any(|above| matches!(nodes.kind(above), AstKind::CatchClause(_)));
    let block = inside().find(|above| matches!(nodes.kind(*above), AstKind::BlockStatement(_)));
    in_catch
        || block.map(|block| nodes.kind(block).span()).is_some_and(|block| {
            let mut closes = false;
            let throws = sources.nodes.within(block).any(|(_, kind)| {
                closes |= matches!(kind, AstKind::CallExpression(call)
                    if method(call).is_some_and(|(name, _)| CLOSES.contains(&name)));
                matches!(kind, AstKind::ThrowStatement(_))
            });
            throws || closes && !answers(sources, block)
        })
}

/// Whether the handler stops after an answer: it leaves on a flag that it sets once it has read one.
fn settles(sources: &Sources, handler: NodeId) -> bool {
    let (flags, body) = (flags(sources, handler), sources.kind(handler).span());
    sources.nodes.within(body).any(|(id, kind)| {
        let AstKind::AssignmentExpression(set) = kind else {
            return false;
        };
        let Expression::BooleanLiteral(literal) = set.right.get_inner_expression() else {
            return false;
        };
        flags.contains(&(sources.nodes.text(set.left.span()), literal.value)) && !fails(sources, id, body)
    })
}

pub fn waits_for_one(sources: &Sources, add: &Add) -> bool {
    let Some(handler) = sources.function_around(add.id) else {
        return false;
    };
    let once = sources
        .index
        .listeners
        .get(&handler)
        .is_some_and(|found| found.iter().all(|listener| listener.once));
    once || takes_itself_off(sources, handler, sources.kind(handler).span(), 0) || settles(sources, handler)
}

const MANY: [&str; 4] = ["split", "forEach", "map", "matchAll"];

/// `child.kill()` or `socket.end()` whenever a line is read.
fn closes(statement: &Statement) -> bool {
    let Statement::ExpressionStatement(stated) = statement else {
        return false;
    };
    let Expression::CallExpression(call) = stated.expression.get_inner_expression() else {
        return false;
    };
    method(call).is_some_and(|(name, _)| ENDS.contains(&name))
}

/// Whether the handler takes one line and no more: it empties the kept text or closes the source, nothing in it goes
/// round, and no function that it calls reads that text.
pub fn takes_one_line(sources: &Sources, add: &Add) -> bool {
    let Some(handler) = sources.function_around(add.id) else {
        return false;
    };
    let body = sources.kind(handler).span();
    let empties = sources.index.assignments.iter().any(|set| {
        body.contains_inclusive(set.span)
            && sources.nodes.text(set.left.span()) == add.name
            && matches!(set.right.get_inner_expression(), Expression::StringLiteral(text) if text.value.is_empty())
    });
    let closed = statements(sources, handler).iter().any(closes);
    (empties || closed)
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
