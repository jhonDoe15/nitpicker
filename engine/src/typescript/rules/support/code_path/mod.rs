//! ESLint's code path analysis (`lib/linter/code-path-analysis` of ESLint 10.9.1) on the ESTree-shaped view: the
//! file walked in the order ESLint walks it, with the code path events it fires between the node events. A rule
//! written against `onCodePathStart`, `onCodePathSegmentStart` and the node handlers ports to a `Listener`.
mod analyzer;
mod keys;
mod links;
pub mod segments;
mod state;
#[cfg(test)]
mod tests;

use super::view::{Node, Value};
use analyzer::Event;
pub use state::Ends;
use segments::{Graph, SegmentId};

/// The events of a walk, in the order ESLint fires them. A segment event says whether the segment is reachable:
/// `onCodePathSegmentStart` when it is, `onUnreachableCodePathSegmentStart` when not.
pub trait Listener<'v> {
    fn code_path_start(&mut self, _node: Node<'v>) {}
    fn code_path_end(&mut self, _node: Node<'v>) {}
    /// `onCodePathEnd` with the code path's ends, against the finished graph.
    fn code_path_ended(&mut self, node: Node<'v>, _ends: &Ends, _graph: &Graph) {
        self.code_path_end(node);
    }
    fn segment_start(&mut self, _segment: SegmentId, _reachable: bool, _graph: &Graph) {}
    fn segment_end(&mut self, _segment: SegmentId, _reachable: bool) {}
    /// `onCodePathSegmentLoop`, for a loop between two reachable segments.
    fn segment_loop(&mut self, _from: SegmentId, _to: SegmentId) {}
    /// The node handlers of the rule, after the code path events of entering the node.
    fn enter(&mut self, _node: Node<'v>) {}
    /// The `:exit` handlers of the rule, after the code path events of leaving the node and before its code path ends.
    fn leave(&mut self, _node: Node<'v>) {}
}

/// The children ESLint walks into, in walk order: the fields of the node's visitor keys, or every field that holds a
/// node for a type the keys do not name.
pub fn walked_children<'v>(node: Node<'v>) -> Vec<Node<'v>> {
    let values: Vec<Value> = match keys::keys(node.kind()) {
        Some(keys) => keys.iter().map(|key| node.get(key)).collect(),
        None => node.fields().map(|(_, value)| value).collect(),
    };
    let mut found = Vec::new();
    for value in values {
        match value {
            Value::Node(index) => found.push(node.view.at(index)),
            Value::List(..) => found.extend(node.view.items(value).iter().filter_map(|item| match item {
                Value::Node(index) => Some(node.view.at(*index)),
                _ => None,
            })),
            _ => {}
        }
    }
    found.retain(|child| !child.kind().is_empty());
    found.into_iter().map(unparenthesized).collect()
}

/// The type inside parentheses: typescript-estree has no node for them, the view keeps oxc's.
fn unparenthesized(mut node: Node) -> Node {
    while node.is("TSParenthesizedType") && let Some(inner) = node.node("typeAnnotation") {
        node = inner;
    }
    node
}

enum Step {
    Enter(u32),
    Leave(u32),
}

/// Walks the file from `root` as ESLint's traverser does, then fires the code path events and the node events on
/// `listener` in the order the walk met them, against the finished graph.
pub fn walk<'v>(root: Node<'v>, listener: &mut dyn Listener<'v>) {
    walk_as(root, listener, false);
}

/// `walk` with the older copy of this analysis `eslint-plugin-react-hooks` bundles: a `yield` is only a throwable
/// node, only a `try` block (not a `catch` before a `finally`) gets a throwable path, and `&&` does not feed `??`.
pub fn walk_bundled<'v>(root: Node<'v>, listener: &mut dyn Listener<'v>) {
    walk_as(root, listener, true);
}

fn walk_as<'v>(root: Node<'v>, listener: &mut dyn Listener<'v>, bundled: bool) {
    let mut analyzer = analyzer::Analyzer::default();
    analyzer.bundled = bundled;
    let view = root.view;
    let mut pending = vec![Step::Enter(root.index)];
    while let Some(step) = pending.pop() {
        match step {
            Step::Enter(index) => {
                let node = view.at(index);
                analyzer.enter(node);
                pending.push(Step::Leave(index));
                pending.extend(walked_children(node).into_iter().rev().map(|child| Step::Enter(child.index)));
            }
            Step::Leave(index) => analyzer.leave(view.at(index)),
        }
    }
    let graph = &analyzer.graph;
    for event in analyzer.events {
        match event {
            Event::PathStart(node) => listener.code_path_start(node),
            Event::PathEnd(node, ends) => listener.code_path_ended(node, &ends, graph),
            Event::SegmentStart(segment) => listener.segment_start(segment, graph.segment(segment).reachable, graph),
            Event::SegmentEnd(segment) => listener.segment_end(segment, graph.segment(segment).reachable),
            Event::Loop(from, to) => listener.segment_loop(from, to),
            Event::Enter(node) => listener.enter(node),
            Event::Leave(node) => listener.leave(node),
        }
    }
}
