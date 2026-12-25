//! `code-path-analyzer.js` of ESLint 10.9.1: what each node does to the code path it is in, before its handlers run,
//! after its `:exit` handlers, and as it enters and leaves its parent's fields.
use super::segments::{Graph, SegmentId};
use super::state::{ChoiceKind, Ends, LoopKind, State};
use crate::typescript::rules::support::view::{Node, Value};

/// An event of the walk, kept until the walk ends: ESLint runs the analysis over the whole file before any rule
/// handler, so a handler sees each segment as the finished graph has it.
pub enum Event<'v> {
    PathStart(Node<'v>),
    PathEnd(Node<'v>, Ends),
    SegmentStart(SegmentId),
    SegmentEnd(SegmentId),
    Loop(SegmentId, SegmentId),
    Enter(Node<'v>),
    Leave(Node<'v>),
}

#[derive(Default)]
pub struct Analyzer<'v> {
    pub graph: Graph,
    pub events: Vec<Event<'v>>,
    paths: Vec<State>,
    /// Analyse as the copy `eslint-plugin-react-hooks` bundles: see `State::bundled`.
    pub bundled: bool,
}

const LOOPS: [&str; 5] = [
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
];

fn is_field(parent: Node, key: &str, node: Node) -> bool {
    parent.node(key) == Some(node)
}

fn first_of(parent: Node, key: &str, node: Node) -> bool {
    parent.list(key).first().copied().flatten() == Some(node)
}

fn is_property_definition_value(node: Node) -> bool {
    node.parent()
        .is_some_and(|parent| parent.is("PropertyDefinition") && is_field(parent, "value", node))
}

fn logical_kind(operator: &str) -> Option<ChoiceKind> {
    match operator {
        "&&" | "&&=" => Some(ChoiceKind::And),
        "||" | "||=" => Some(ChoiceKind::Or),
        "??" | "??=" => Some(ChoiceKind::Nullish),
        _ => None,
    }
}

fn operator(node: Node) -> String {
    node.text("operator").map(|text| text.into_owned()).unwrap_or_default()
}

fn handled_logical(node: Node) -> Option<ChoiceKind> {
    let operator = operator(node);
    let logical = node.is("LogicalExpression") && matches!(operator.as_str(), "&&" | "||" | "??");
    let assignment = node.is("AssignmentExpression") && matches!(operator.as_str(), "&&=" | "||=" | "??=");
    if logical || assignment {
        logical_kind(&operator)
    } else {
        None
    }
}

/// `isForkingByTrueOrFalse`.
fn forks_by_truth(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "ConditionalExpression" | "IfStatement" | "WhileStatement" | "DoWhileStatement" | "ForStatement" => {
            is_field(parent, "test", node)
        }
        "LogicalExpression" => matches!(operator(parent).as_str(), "&&" | "||" | "??"),
        "AssignmentExpression" => matches!(operator(parent).as_str(), "&&=" | "||=" | "??="),
        _ => false,
    }
}

/// `getBooleanValueIfSimpleConstant`: `Boolean(node.value)` of a literal.
fn constant_truth(node: Node) -> Option<bool> {
    if !node.is("Literal") {
        return None;
    }
    Some(match node.get("value") {
        Value::Bool(value) => value,
        Value::Number(value) => value != 0.0 && !value.is_nan(),
        Value::Text(start, end, _) => start != end,
        _ if node.has("bigint") => node.text("bigint").is_some_and(|digits| {
            digits
                .trim_start_matches(['0', 'x', 'X', 'o', 'O', 'b', 'B', '_'])
                .chars()
                .any(|digit| digit != '0' && digit != '_')
        }),
        _ => !node.is_null_value(),
    })
}

fn label_of(node: Node) -> Option<String> {
    let parent = node.parent().filter(|parent| parent.is("LabeledStatement"))?;
    parent
        .node("label")
        .and_then(|label| label.name())
        .map(|name| name.into_owned())
}

fn breakable(kind: &str) -> bool {
    LOOPS.contains(&kind) || kind == "SwitchStatement"
}

/// `isIdentifierReference`.
fn is_identifier_reference(node: Node) -> bool {
    let Some(parent) = node.parent() else { return true };
    match parent.kind() {
        "LabeledStatement"
        | "BreakStatement"
        | "ContinueStatement"
        | "ArrayPattern"
        | "RestElement"
        | "ImportSpecifier"
        | "ImportDefaultSpecifier"
        | "ImportNamespaceSpecifier"
        | "CatchClause" => false,
        "FunctionDeclaration"
        | "FunctionExpression"
        | "ArrowFunctionExpression"
        | "ClassDeclaration"
        | "ClassExpression"
        | "VariableDeclarator" => !is_field(parent, "id", node),
        "Property" | "PropertyDefinition" | "MethodDefinition" => {
            !is_field(parent, "key", node) || parent.flag("computed") || parent.flag("shorthand")
        }
        _ => true,
    }
}

fn loop_kind(kind: &str) -> LoopKind {
    match kind {
        "WhileStatement" => LoopKind::While,
        "DoWhileStatement" => LoopKind::DoWhile,
        "ForStatement" => LoopKind::For,
        "ForInStatement" => LoopKind::ForIn,
        _ => LoopKind::ForOf,
    }
}

impl<'v> Analyzer<'v> {
    fn state(&mut self) -> (&mut State, &mut Graph) {
        (self.paths.last_mut().expect("code path"), &mut self.graph)
    }

    /// Announces the loops the last state change linked.
    fn announce_loops(&mut self) {
        let Some(state) = self.paths.last_mut() else { return };
        for (from, to) in std::mem::take(&mut state.looped) {
            if self.graph.segment(from).reachable && self.graph.segment(to).reachable {
                self.events.push(Event::Loop(from, to));
            }
        }
    }

    /// `forwardCurrentToHead`: leaves the segments the path is no longer in and enters its new head segments.
    fn forward(&mut self) {
        self.announce_loops();
        let Some(state) = self.paths.last_mut() else { return };
        let current = std::mem::take(&mut state.current);
        let head = state.head(&self.graph);
        let end = current.len().max(head.len());
        for at in 0..end {
            if let Some(segment) = current.get(at).copied().filter(|segment| head.get(at) != Some(segment)) {
                self.events.push(Event::SegmentEnd(segment));
            }
        }
        self.paths.last_mut().expect("code path").current = head.clone();
        for at in 0..end {
            if let Some(segment) = head.get(at).copied().filter(|segment| current.get(at) != Some(segment)) {
                self.graph.mark_used(segment);
                self.events.push(Event::SegmentStart(segment));
            }
        }
    }

    fn start_path(&mut self, node: Node<'v>) {
        if !self.paths.is_empty() {
            self.forward();
        }
        let state = State::new(&mut self.graph, self.bundled);
        self.paths.push(state);
        self.events.push(Event::PathStart(node));
    }

    fn end_path(&mut self, node: Node<'v>) {
        let state = self.paths.last_mut().expect("code path");
        state.make_final(&self.graph);
        for segment in std::mem::take(&mut state.current) {
            self.events.push(Event::SegmentEnd(segment));
        }
        let mut ends = std::mem::take(&mut state.ends);
        ends.at = self.graph.now();
        self.events.push(Event::PathEnd(node, ends));
        self.paths.pop();
    }

    /// `preprocess`: what entering a field of the parent does to the path.
    fn preprocess(&mut self, node: Node<'v>, parent: Node<'v>) {
        let (state, graph) = self.state();
        match parent.kind() {
            "CallExpression" if parent.flag("optional") && first_of(parent, "arguments", node) => {
                state.make_optional_right(graph)
            }
            "MemberExpression" if parent.flag("optional") && is_field(parent, "property", node) => {
                state.make_optional_right(graph)
            }
            "LogicalExpression" | "AssignmentExpression"
                if is_field(parent, "right", node) && handled_logical(parent).is_some() =>
            {
                state.make_logical_right(graph)
            }
            "ConditionalExpression" | "IfStatement" if is_field(parent, "consequent", node) => {
                state.make_if_consequent(graph)
            }
            "ConditionalExpression" | "IfStatement" if is_field(parent, "alternate", node) => {
                state.make_if_alternate(graph)
            }
            "SwitchCase" if first_of(parent, "consequent", node) => {
                state.make_switch_case_body(graph, false, parent.node("test").is_none())
            }
            "TryStatement" if is_field(parent, "handler", node) => state.make_catch_block(graph),
            "TryStatement" if is_field(parent, "finalizer", node) => state.make_finally_block(graph),
            "WhileStatement" if is_field(parent, "test", node) => state.make_while_test(graph, constant_truth(node)),
            "WhileStatement" => state.make_while_body(graph),
            "DoWhileStatement" if is_field(parent, "body", node) => state.make_do_while_body(graph),
            "DoWhileStatement" => state.make_do_while_test(graph, constant_truth(node)),
            "ForStatement" if is_field(parent, "test", node) => state.make_for_test(graph, constant_truth(node)),
            "ForStatement" if is_field(parent, "update", node) => state.make_for_update(graph),
            "ForStatement" if is_field(parent, "body", node) => state.make_for_body(graph),
            "ForInStatement" | "ForOfStatement" if is_field(parent, "left", node) => state.make_for_in_of_left(graph),
            "ForInStatement" | "ForOfStatement" if is_field(parent, "right", node) => state.make_for_in_of_right(graph),
            "ForInStatement" | "ForOfStatement" => state.make_for_in_of_body(graph),
            "AssignmentPattern" if is_field(parent, "right", node) => {
                state.push_fork(graph, false);
                state.fork_bypass_path(graph);
                state.fork_path(graph);
            }
            _ => {}
        }
    }

    /// `processCodePathToEnter`.
    fn process_enter(&mut self, node: Node<'v>) {
        if is_property_definition_value(node) {
            self.start_path(node);
        }
        let kind = node.kind();
        if matches!(
            kind,
            "Program" | "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" | "StaticBlock"
        ) {
            self.start_path(node);
        }
        let (state, graph) = self.state();
        match kind {
            "ChainExpression" => state.push_chain(),
            "CallExpression" | "MemberExpression" if node.flag("optional") => state.make_optional_node(graph),
            "LogicalExpression" | "AssignmentExpression" => {
                if let Some(choice) = handled_logical(node) {
                    state.push_choice(graph, choice, forks_by_truth(node));
                }
            }
            "ConditionalExpression" | "IfStatement" => state.push_choice(graph, ChoiceKind::Test, false),
            "SwitchStatement" => {
                let has_case = node.nodes("cases").iter().any(|case| case.node("test").is_some());
                state.push_switch(graph, has_case, label_of(node));
            }
            "TryStatement" => state.push_try(graph, node.node("finalizer").is_some()),
            "SwitchCase" => {
                let parent = node.parent().expect("switch");
                if !is_field(parent, "discriminant", node) && !first_of(parent, "cases", node) {
                    state.fork_path(graph);
                }
            }
            _ if LOOPS.contains(&kind) => state.push_loop(graph, loop_kind(kind), label_of(node)),
            "LabeledStatement" if !node.node("body").is_some_and(|body| breakable(body.kind())) => {
                let label = node
                    .node("label")
                    .and_then(|label| label.name())
                    .map(|name| name.into_owned());
                state.push_break(graph, false, label);
            }
            _ => {}
        }
        self.forward();
    }

    /// `processCodePathToExit`.
    fn process_exit(&mut self, node: Node<'v>) {
        let kind = node.kind();
        if matches!(
            kind,
            "BreakStatement" | "ContinueStatement" | "ReturnStatement" | "ThrowStatement"
        ) {
            let label = node
                .node("label")
                .and_then(|label| label.name())
                .map(|name| name.into_owned());
            self.forward();
            let (state, graph) = self.state();
            match kind {
                "BreakStatement" => state.make_break(graph, label.as_deref()),
                "ContinueStatement" => state.make_continue(graph, label.as_deref()),
                "ReturnStatement" => state.make_return(graph),
                _ => state.make_throw(graph),
            }
            self.announce_loops();
            return;
        }
        let (state, graph) = self.state();
        let mut forward = true;
        match kind {
            "ChainExpression" => state.pop_chain(graph),
            "IfStatement" | "ConditionalExpression" => {
                state.pop_choice(graph);
            }
            "LogicalExpression" | "AssignmentExpression" => {
                if handled_logical(node).is_some() {
                    state.pop_choice(graph);
                }
            }
            "SwitchStatement" => state.pop_switch(graph),
            "SwitchCase" => {
                if node.nodes("consequent").is_empty() {
                    state.make_switch_case_body(graph, true, node.node("test").is_none());
                }
                forward = !graph.is_reachable(state.fork);
            }
            "TryStatement" => state.pop_try(graph),
            "Identifier" if is_identifier_reference(node) => {
                state.make_first_throwable_path_in_try_or_catch(graph);
                forward = false;
            }
            "CallExpression" | "ImportExpression" | "MemberExpression" | "NewExpression" => {
                state.make_first_throwable_path_in_try_or_catch(graph)
            }
            "YieldExpression" if state.bundled => state.make_first_throwable_path_in_try_or_catch(graph),
            "YieldExpression" => state.make_yield(graph),
            _ if LOOPS.contains(&kind) => state.pop_loop(graph),
            "AssignmentPattern" => {
                state.pop_fork(graph);
            }
            "LabeledStatement" if !node.node("body").is_some_and(|body| breakable(body.kind())) => {
                state.pop_break(graph);
            }
            _ => {}
        }
        if forward {
            self.forward();
        }
        self.announce_loops();
    }

    /// `postprocess`.
    fn postprocess(&mut self, node: Node<'v>) {
        let kind = node.kind();
        if matches!(
            kind,
            "Program" | "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" | "StaticBlock"
        ) {
            self.end_path(node);
        } else if kind == "CallExpression" && node.flag("optional") && node.nodes("arguments").is_empty() {
            let (state, graph) = self.state();
            state.make_optional_right(graph);
        }
        if is_property_definition_value(node) {
            self.end_path(node);
        }
    }

    pub fn enter(&mut self, node: Node<'v>) {
        if let Some(parent) = node.parent() {
            self.preprocess(node, parent);
        }
        self.process_enter(node);
        self.events.push(Event::Enter(node));
    }

    pub fn leave(&mut self, node: Node<'v>) {
        self.process_exit(node);
        self.events.push(Event::Leave(node));
        self.postprocess(node);
    }
}
