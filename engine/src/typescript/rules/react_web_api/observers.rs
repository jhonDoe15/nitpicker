//! `react-web-api/no-leaked-resize-observer` and `react-web-api/no-leaked-intersection-observer`: an observer made
//! in an effect callback that is never kept, or whose observed elements are never let go.
use super::values::{enclosing_target, resolve, target_equal};
use super::{callee_name, phase_of, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub const RESIZE: &str = "react-web-api/no-leaked-resize-observer";
pub const INTERSECTION: &str = "react-web-api/no-leaked-intersection-observer";
const CONDITIONALS: [&str; 9] = [
    "DoWhileStatement",
    "ForInStatement",
    "ForOfStatement",
    "ForStatement",
    "WhileStatement",
    "IfStatement",
    "SwitchStatement",
    "LogicalExpression",
    "ConditionalExpression",
];

struct Observer {
    rule: &'static str,
    class: &'static str,
    article: &'static str,
}

const RESIZE_OBSERVER: Observer = Observer {
    rule: RESIZE,
    class: "ResizeObserver",
    article: "A",
};
const INTERSECTION_OBSERVER: Observer = Observer {
    rule: INTERSECTION,
    class: "IntersectionObserver",
    article: "An",
};

/// A call of `observe`, `unobserve` or `disconnect`, the observer it is called on, and the element it is given.
struct Use<'s> {
    call: Node<'s>,
    observer: Node<'s>,
    element: Option<Node<'s>>,
}

pub fn resize(context: &mut Context) {
    run(context, &RESIZE_OBSERVER);
}

pub fn intersection(context: &mut Context) {
    run(context, &INTERSECTION_OBSERVER);
}

/// `isNewObserver`.
fn is_new(node: Node, class: &str) -> bool {
    node.is("NewExpression")
        && node
            .node("callee")
            .map(unwrap)
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some(class))
}

/// `isFromObserver`.
fn from_observer(scopes: &Scopes, node: Node, class: &str) -> bool {
    match node.kind() {
        "Identifier" => resolve(scopes, node)
            .map(unwrap)
            .is_some_and(|init| is_new(init, class)),
        "MemberExpression" => node
            .node("object")
            .is_some_and(|object| from_observer(scopes, object, class)),
        _ => false,
    }
}

fn run(context: &mut Context, kind: &Observer) {
    if !context.file.text.contains(kind.class) {
        return;
    }
    let Some((view, scopes)) = context.estree else { return };
    let (mut observers, mut observed, mut unobserved, mut disconnected) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for node in view.program().subtree() {
        if node.is("NewExpression") {
            let Some((_, phase)) = phase_of(node) else { continue };
            if !is_new(node, kind.class) {
                continue;
            }
            match enclosing_target(node) {
                Some(id) => observers.push((id, node, phase)),
                None => {
                    let message = format!(
                        "{} '{}' instance created in component or custom hook must be assigned to a variable for proper cleanup.",
                        kind.article, kind.class
                    );
                    context.report_range(kind.rule, node.start(), Some(node.end()), message);
                }
            }
            continue;
        }
        if !node.is("CallExpression") || phase_of(node).is_none() {
            continue;
        }
        let Some(callee) = node
            .node("callee")
            .map(unwrap)
            .filter(|callee| callee.is("MemberExpression"))
        else {
            continue;
        };
        let Some(observer) = callee.node("object") else {
            continue;
        };
        let Some(method) =
            callee_name(node).filter(|name| matches!(name.as_str(), "observe" | "unobserve" | "disconnect"))
        else {
            continue;
        };
        if !from_observer(scopes, callee, kind.class) {
            continue;
        }
        let element = node.nodes("arguments").into_iter().next();
        let found = Use {
            call: node,
            observer,
            element,
        };
        match method.as_str() {
            "disconnect" => disconnected.push(found),
            _ if element.is_none() => {}
            "observe" => observed.push(found),
            _ => unobserved.push(found),
        }
    }
    for (id, made, phase) in observers {
        let inside = |call: Node| call.ancestors().any(|ancestor| ancestor == made);
        if disconnected
            .iter()
            .any(|found| !inside(found.call) && target_equal(scopes, found.observer, id))
        {
            continue;
        }
        let matched: Vec<&Use> = observed
            .iter()
            .filter(|found| target_equal(scopes, found.observer, id))
            .collect();
        let released: Vec<&Use> = unobserved
            .iter()
            .filter(|found| target_equal(scopes, found.observer, id))
            .collect();
        let dynamic = |ancestor: &Node| {
            ancestor.is("CallExpression") || CONDITIONALS.contains(&ancestor.kind()) || *ancestor == phase
        };
        if matched
            .iter()
            .any(|found| found.call.ancestors().find(dynamic) != Some(phase))
        {
            let message = format!(
                "Dynamically added '{0}.observe' should be cleared all at once using '{0}.disconnect' in the cleanup function.",
                kind.class
            );
            context.report_range(kind.rule, made.start(), Some(made.end()), message);
            continue;
        }
        for found in matched {
            let Some(element) = found.element else { continue };
            if released.iter().any(|release| {
                release
                    .element
                    .is_some_and(|other| target_equal(scopes, other, element))
            }) {
                continue;
            }
            let message = format!(
                "{} '{}' instance created in 'useEffect' must be disconnected in the cleanup function.",
                kind.article, kind.class
            );
            context.report_range(kind.rule, found.call.start(), Some(found.call.end()), message);
        }
    }
}
