//! What `RulesOfHooks.ts` reports when a code path ends, for each hook called on one of its segments.
use super::Report;
use super::names::{
    function_name, is_component_name, is_forward_ref_callback, is_hook, is_inside, is_inside_component_or_hook,
    is_memo_callback, is_react_function,
};
use super::paths::{INFINITY, Paths};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::code_path::Ends;
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};
use crate::typescript::rules::support::view::Node;
use oxc_ast::Comment;

const SUPPRESSION: &str = "$FlowFixMe[react-rule-hook]";
const CLASS_MEMBERS: [&str; 3] = ["MethodDefinition", "ClassProperty", "PropertyDefinition"];

/// `hasFlowSuppression`: a comment ending on the line before the hook that suppresses it.
fn suppressed(context: &Context, hook: Node) -> bool {
    let line = context.file.lines.line(hook.start());
    context.file.program.comments.iter().any(|comment: &Comment| {
        let value = context
            .file
            .slice(comment.content_span().start, comment.content_span().end);
        value.contains(SUPPRESSION) && context.file.lines.line(comment.span.end) + 1 == line
    })
}

/// The reports for one code path, or `None` when a count ran too deep.
pub fn of_path<'s>(
    context: &Context<'_, 's>,
    path: Node<'s>,
    hooks: &[(SegmentId, Vec<Node<'s>>)],
    ends: &Ends,
    graph: &Graph,
) -> Option<Vec<Report<'s>>> {
    let mut paths = Paths::new(graph, ends);
    let all = paths.to_end(ends.initial, &mut Vec::new());
    let name = function_name(path);
    let somewhere_inside = is_inside_component_or_hook(path);
    let directly_inside = match name {
        Some(name) => is_component_name(name) || is_hook(name),
        None => is_forward_ref_callback(path) || is_memo_callback(path),
    };
    let mut shortest_final = INFINITY;
    for segment in &ends.finals {
        if graph.segment(*segment).reachable {
            shortest_final = shortest_final.min(paths.shortest_to_start(*segment, 0));
        }
    }
    let text = |node: Node| context.file.slice(node.start(), node.end()).to_string();
    let mut reports = Vec::new();
    for (segment, called) in hooks {
        let found = graph.segment(*segment);
        if !found.reachable {
            continue;
        }
        let to_start = paths.shortest_to_start(*segment, 0);
        let early_return = if graph.next_at(*segment, ends.at).is_empty() {
            shortest_final <= to_start
        } else {
            shortest_final < to_start
        };
        let through = paths.from_start(*segment, &mut Vec::new()) * paths.to_end(*segment, &mut Vec::new());
        let cycled = paths.cyclic.contains(segment);
        for hook in called {
            if suppressed(context, *hook) {
                continue;
            }
            let hook_text = text(*hook);
            let is_use = is_react_function(*hook, "use");
            let mut report = |message: String| reports.push(Report { node: *hook, message });
            if is_use && is_inside(*hook, &["TryStatement", "CatchClause"]) {
                report(format!(
                    "React Hook \"{hook_text}\" cannot be called in a try/catch block."
                ));
            }
            let in_do_while = is_inside(*hook, &["DoWhileStatement"]);
            if (cycled || in_do_while) && !is_use {
                report(format!(
                    "React Hook \"{hook_text}\" may be executed more than once. Possibly because it is called in a loop. React Hooks must be called in the exact same order in every component render."
                ));
            }
            let holder = path
                .parent()
                .filter(|parent| CLASS_MEMBERS.contains(&parent.kind()) && parent.node("value") == Some(path));
            if directly_inside {
                if path.flag("async") {
                    report(format!(
                        "React Hook \"{hook_text}\" cannot be called in an async function."
                    ));
                }
                if !cycled && through != all && !is_use && !in_do_while {
                    let tail = if early_return {
                        " Did you accidentally call a React Hook after an early return?"
                    } else {
                        ""
                    };
                    report(format!(
                        "React Hook \"{hook_text}\" is called conditionally. React Hooks must be called in the exact same order in every component render.{tail}"
                    ));
                }
            } else if holder.is_some() {
                report(format!(
                    "React Hook \"{hook_text}\" cannot be called in a class component. React Hooks must be called in a React function component or a custom React Hook function."
                ));
            } else if let Some(name) = name {
                let function = text(name);
                report(format!(
                    "React Hook \"{hook_text}\" is called in function \"{function}\" that is neither a React function component nor a custom React Hook function. React component names must start with an uppercase letter. React Hook names must start with the word \"use\"."
                ));
            } else if path.is("Program") {
                report(format!(
                    "React Hook \"{hook_text}\" cannot be called at the top level. React Hooks must be called in a React function component or a custom React Hook function."
                ));
            } else if somewhere_inside && !is_use {
                report(format!(
                    "React Hook \"{hook_text}\" cannot be called inside a callback. React Hooks must be called in a React function component or a custom React Hook function."
                ));
            }
        }
    }
    (!paths.too_deep).then_some(reports)
}
