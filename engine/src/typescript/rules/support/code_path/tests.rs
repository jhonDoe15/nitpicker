use super::segments::{Graph, SegmentId};
use super::{Listener, walk};
use crate::typescript::rules::support::view::{Node, View};
use std::collections::HashMap;

/// The events of a walk as ESLint's `onCodePath*` handlers and its `*` and `*:exit` selectors see them, each segment
/// named by the order it first shows up in.
#[derive(Default)]
struct Trace {
    events: Vec<String>,
    names: HashMap<SegmentId, usize>,
}

impl Trace {
    fn name(&mut self, segment: SegmentId) -> usize {
        let next = self.names.len();
        *self.names.entry(segment).or_insert(next)
    }
}

impl<'v> Listener<'v> for Trace {
    fn code_path_start(&mut self, node: Node<'v>) {
        self.events.push(format!("P {}", node.kind()));
    }
    fn code_path_end(&mut self, node: Node<'v>) {
        self.events.push(format!("Q {}", node.kind()));
    }
    fn segment_start(&mut self, segment: SegmentId, reachable: bool, graph: &Graph) {
        let name = self.name(segment);
        if reachable {
            let before: Vec<String> = graph
                .segment(segment)
                .prev
                .clone()
                .into_iter()
                .map(|prev| self.name(prev).to_string())
                .collect();
            self.events.push(format!("S {name} [{}]", before.join(",")));
        } else {
            self.events.push(format!("U {name}"));
        }
    }
    fn segment_end(&mut self, segment: SegmentId, reachable: bool) {
        let name = self.name(segment);
        self.events
            .push(format!("{} {name}", if reachable { "T" } else { "V" }));
    }
    fn segment_loop(&mut self, from: SegmentId, to: SegmentId) {
        let (from, to) = (self.name(from), self.name(to));
        self.events.push(format!("L {from} {to}"));
    }
    fn enter(&mut self, node: Node<'v>) {
        self.events.push(format!("E {}", node.kind()));
    }
    fn leave(&mut self, node: Node<'v>) {
        self.events.push(format!("X {}", node.kind()));
    }
}

fn trace(path: &str, text: &str) -> Vec<String> {
    crate::typescript::with_parsed_module(path, text, |file| {
        let view = View::of(file.program, file.halves);
        let mut trace = Trace::default();
        walk(view.program(), &mut trace);
        trace.events
    })
}

fn segment_starts(text: &str) -> Vec<String> {
    trace("a.ts", text)
        .into_iter()
        .filter(|event| !event.starts_with('E') && !event.starts_with('X'))
        .collect()
}

#[test]
fn an_if_statement_joins_both_branches() {
    let events = segment_starts("if (a) { b(); } else { c(); }\nd();");
    assert_eq!(
        events,
        [
            "P Program",
            "S 0 []",
            "T 0",
            "S 1 [0]",
            "T 1",
            "S 2 [0]",
            "T 2",
            "S 3 [1,2]",
            "T 3",
            "Q Program"
        ]
    );
}

#[test]
fn a_return_leaves_the_rest_unreachable() {
    let events = segment_starts("function f() { return; g(); }");
    assert_eq!(
        events,
        [
            "P Program",
            "S 0 []",
            "P FunctionDeclaration",
            "S 1 []",
            "T 1",
            "U 2",
            "V 2",
            "Q FunctionDeclaration",
            "T 0",
            "Q Program"
        ]
    );
}

/// Writes the trace of each file of the list `CODE_PATH_TRACE_LIST` names to `CODE_PATH_TRACE_OUT` as JSON, for
/// comparison with what ESLint fires on the same files.
#[test]
#[ignore]
fn traces_of_listed_files() {
    let list = std::env::var("CODE_PATH_TRACE_LIST").expect("list");
    let out = std::env::var("CODE_PATH_TRACE_OUT").expect("out");
    let mut traced = serde_json::Map::new();
    for path in std::fs::read_to_string(list)
        .expect("list")
        .lines()
        .filter(|line| !line.is_empty())
    {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let found = std::panic::catch_unwind(|| trace(path, &text)).unwrap_or_else(|_| vec!["!panic".to_string()]);
        let found = if std::env::var("TRACE_HASH").as_deref() == Ok("1") {
            use sha2::Digest;
            vec![
                sha2::Sha256::digest(found.join("\n").as_bytes())
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
            ]
        } else {
            found
        };
        traced.insert(path.to_string(), serde_json::json!(found));
    }
    std::fs::write(out, serde_json::Value::Object(traced).to_string()).expect("write");
}
