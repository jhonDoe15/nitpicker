//! The ways through loops, `switch` and labels, and what a condition tells the way that passes it.
use super::super::File;
use super::super::answers::Channel;
use super::super::answers::continuation::is_error_name;
use super::super::conditions::{bare, is_open_check, plain_text};
use super::super::empty;
use super::super::work;
use super::state::{Stage, State, settled};
use super::{Flow, Jump, Run};
use crate::typescript::rules::handlers::walk::named_member;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const WITH_TEXT_ON_FAILURE: [&str; 2] = ["exec", "execFile"];

fn label_of(node: Node) -> Option<String> {
    let labeled = node.parent().filter(|parent| parent.is("LabeledStatement"))?;
    labeled.node("label")?.name().map(|name| name.into_owned())
}

fn pattern_names(pattern: Node) -> Vec<Node> {
    let bound = |node: &Node| {
        let is_key = node.parent().is_some_and(|parent| {
            parent.is("Property") && parent.node("key") == Some(*node) && !parent.flag("shorthand")
        });
        node.is("Identifier") && !is_key
    };
    pattern.subtree().filter(bound).collect()
}

/// Whether the condition itself says that the response is gone: `res.headersSent`.
fn says_answered(file: &File, test: Node, holds: bool) -> bool {
    let test = bare(test);
    match test
        .node("argument")
        .filter(|_| test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!"))
    {
        Some(inner) => says_answered(file, inner, !holds),
        None => holds && is_open_check(file, test),
    }
}

impl<'s> Run<'_, '_, 's> {
    /// The state of a way for which the condition held or failed.
    pub fn assume(&self, test: Node<'s>, holds: bool, state: &State) -> State {
        let conditions = self.conditions();
        let mut after = state.clone();
        after.learn(conditions.fact(test, holds, state));
        if after.stage == Stage::Open && says_answered(self.file, test, holds) {
            after.stage = Stage::Answered;
        }
        let nodes = || std::iter::once(test).chain(test.subtree());
        if self.answer.channel == Channel::Continuation
            && nodes().any(|node| self.is_own_callback(node) && conditions.verdict(node, &after) == Some(false))
        {
            after.stage = Stage::Answered;
        }
        for error in
            nodes().filter(|node| node.is("Identifier") && node.name().is_some_and(|name| is_error_name(&name)))
        {
            let beside = self.beside(error);
            if beside.is_empty() || conditions.verdict(error, &after) != Some(true) {
                continue;
            }
            let is_callback = self.file.parameter_of(error).is_some();
            after.missing.extend(beside.iter().cloned());
            if is_callback {
                after.absent.extend(beside);
            }
        }
        after
    }

    /// Whether the name is the callback that the branch answers with; a run that got none has nothing to answer.
    fn is_own_callback(&self, node: Node<'s>) -> bool {
        is_identifier(Some(node), &self.answer.name) && self.file.parameter_of(node).is_some()
    }

    /// The results that stand beside an error: `(err, rows)`, `{ data, error }`, `[error, data]`.
    fn beside(&self, error: Node<'s>) -> Vec<String> {
        let shown = |node: &Node<'s>| node.name().map(|name| name.into_owned());
        if let Some(function) = self.file.parameter_of(error) {
            let params = function.nodes("params");
            let is_first = params
                .first()
                .is_some_and(|first| first.is("Identifier") && first.name() == error.name());
            let call = function
                .parent()
                .filter(|parent| parent.is("CallExpression"))
                .and_then(|call| call.node("callee"));
            let called = call.and_then(|callee| named_member(callee).or_else(|| shown(&callee)));
            let has_text = called.is_some_and(|name| WITH_TEXT_ON_FAILURE.contains(&name.as_str()));
            return if is_first && !has_text {
                params[1..].iter().filter_map(shown).collect()
            } else {
                Vec::new()
            };
        }
        let declared = self
            .file
            .definition(error)
            .filter(|definition| definition.kind == DefKind::Variable);
        let pattern = declared
            .and_then(|definition| definition.node.node("id"))
            .filter(|id| id.is("ObjectPattern") || id.is("ArrayPattern"));
        let others = pattern.map(pattern_names).unwrap_or_default();
        others
            .iter()
            .filter(|name| name.name() != error.name())
            .filter_map(shown)
            .collect()
    }

    /// Ends the jumps that a loop or a `switch` catches; they go on after it.
    pub fn caught(&self, node: Node<'s>, flow: &mut Flow<'s>, takes_continue: bool) -> Vec<State> {
        let own = label_of(node);
        let is_caught = |jump: &Jump| (jump.breaks || takes_continue) && (jump.label.is_none() || jump.label == own);
        let (caught, left) = std::mem::take(&mut flow.jumps).into_iter().partition(is_caught);
        flow.jumps = left;
        caught.into_iter().map(|jump: Jump| jump.state).collect()
    }

    pub fn after_label(&self, statement: Node<'s>, mut flow: Flow<'s>) -> Flow<'s> {
        let label = statement
            .node("label")
            .and_then(|label| label.name())
            .map(|name| name.into_owned());
        let (caught, left): (Vec<Jump>, Vec<Jump>) = std::mem::take(&mut flow.jumps)
            .into_iter()
            .partition(|jump| jump.label == label);
        flow.jumps = left;
        flow.next.extend(caught.into_iter().map(|jump| jump.state));
        flow
    }

    fn never_ends(statement: Node<'s>, text: &str) -> bool {
        match statement.kind() {
            "ForStatement" => statement.node("test").is_none(),
            "WhileStatement" | "DoWhileStatement" => statement
                .node("test")
                .is_some_and(|test| plain_text(text, test) == "true"),
            _ => false,
        }
    }

    /// Where a loop goes on once its body is through: other rounds may have changed what the body writes.
    pub fn after_loop(&self, statement: Node<'s>, flow: &mut Flow<'s>, mut ended: Vec<State>) -> Vec<State> {
        let written = self.file.written(statement);
        ended.iter_mut().for_each(|state| state.forget(&written));
        if Self::never_ends(statement, self.file.text) {
            ended.clear();
        }
        let is_break = |jump: &Jump| jump.breaks;
        let (breaks, rounds): (Vec<Jump>, Vec<Jump>) = std::mem::take(&mut flow.jumps).into_iter().partition(is_break);
        flow.jumps = breaks;
        ended.extend(self.caught(statement, flow, true));
        flow.jumps.extend(rounds);
        if Self::never_ends(statement, self.file.text) {
            self.caught(statement, flow, true);
        } else {
            let mut again = self.caught(statement, flow, true);
            again.iter_mut().for_each(|state| state.forget(&written));
            ended.extend(again);
        }
        settled(ended)
    }

    pub fn loop_statement(&mut self, statement: Node<'s>, mut states: Vec<State>) -> Flow<'s> {
        if let Some(init) = statement.node("init") {
            states = if init.is("VariableDeclaration") {
                self.declaration(init, states)
            } else {
                self.evaluate(statement, init, states)
            };
        }
        if let Some(over) = statement.node("right").filter(|_| !statement.is("ForStatement")) {
            states = self.evaluate(statement, over, states);
        }
        let (idle, mut states): (Vec<State>, Vec<State>) = states
            .into_iter()
            .partition(|state| empty::has_no_rounds(self.file, statement, state));
        let written = self.file.written(statement);
        states.iter_mut().for_each(|state| state.forget(&written));
        let tested = statement.node("test").filter(|_| !statement.is("DoWhileStatement"));
        let (entered, skipped) = match tested {
            Some(test) => self.split(statement, test, &states),
            None => (
                states.clone(),
                if statement.is("DoWhileStatement") {
                    Vec::new()
                } else {
                    states
                },
            ),
        };
        let mut flow = Flow::default();
        let mut ended = self.arm(statement.node("body"), entered, &mut flow);
        ended.extend(skipped);
        ended.extend(idle);
        flow.next = self.after_loop(statement, &mut flow, ended);
        flow
    }

    /// The ways into each case, and the ways no case takes.
    fn case_entries(&self, statement: Node<'s>, states: &[State]) -> (Vec<Vec<State>>, Vec<State>) {
        let cases = statement.nodes("cases");
        let mut entries: Vec<Vec<State>> = cases.iter().map(|_| Vec::new()).collect();
        let mut left = Vec::new();
        let Some(over) = statement.node("discriminant") else {
            return (entries, states.to_vec());
        };
        let conditions = self.conditions();
        for state in states {
            let mut rest = Some(state.clone());
            for (case, entry) in cases.iter().zip(&mut entries) {
                let Some(value) = case.node("test") else { continue };
                let Some(open) = rest.take() else { break };
                let same = conditions.matches(over, value, &open);
                let verdict = conditions.settled(&same.term, &same.reads, &open);
                if verdict != Some(false) {
                    let mut taken = open.clone();
                    taken.learn(same.clone());
                    entry.push(taken);
                }
                rest = Some(open).filter(|_| verdict != Some(true));
                if let Some(rest) = &mut rest {
                    rest.learn(conditions.opposite(&same));
                }
            }
            match cases.iter().position(|case| case.node("test").is_none()) {
                Some(default) => entries[default].extend(rest),
                None => left.extend(rest),
            }
        }
        (entries, left)
    }

    pub fn switch_statement(&mut self, statement: Node<'s>, states: Vec<State>) -> Flow<'s> {
        let states = match statement.node("discriminant") {
            Some(over) => {
                if work::awaits(over) {
                    self.count(statement, over, &states);
                }
                self.pass(over, states)
            }
            None => states,
        };
        let (entries, left) = self.case_entries(statement, &states);
        let mut flow = Flow::default();
        let mut through = Vec::new();
        for (case, entry) in statement.nodes("cases").into_iter().zip(entries) {
            through.extend(entry);
            let body = self.list(&case.nodes("consequent"), settled(through));
            through = flow.leave(body);
        }
        through.extend(left);
        through.extend(self.caught(statement, &mut flow, false));
        flow.next = settled(through);
        flow
    }

    /// The ways into the case that holds an answer.
    pub fn into_case(&self, statement: Node<'s>, case: Node<'s>, states: &[State]) -> Vec<State> {
        let (mut entries, _) = self.case_entries(statement, states);
        let place = statement.nodes("cases").iter().position(|other| *other == case);
        place
            .map(|place| std::mem::take(&mut entries[place]))
            .unwrap_or_default()
    }
}
