//! The statements of a function, one after the other.
use super::{Flow, Run, Site, What};
use crate::typescript::failures::reads::values::{Kind, Value};
use crate::typescript::failures::signs::claims;
use crate::typescript::failures::signs::empty::Empty;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Expression, ForOfStatement, ForStatementInit, Statement, SwitchStatement, TryStatement, VariableDeclaration,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};

impl<'b> Run<'_, 'b> {
    pub(super) fn statements(&mut self, statements: &'b [Statement<'b>]) -> Flow {
        let before = self.because;
        let mut flow = Flow::Next;
        for statement in statements {
            flow = self.statement(statement);
            if self.has_thrown {
                flow = Flow::Returned;
            }
            if flow != Flow::Next {
                break;
            }
        }
        self.because = before;
        flow
    }

    pub(super) fn statement(&mut self, statement: &'b Statement<'b>) -> Flow {
        match statement {
            Statement::ExpressionStatement(line) => {
                self.value(&line.expression);
            }
            Statement::VariableDeclaration(variables) => self.variables(variables),
            Statement::BlockStatement(block) => return self.statements(&block.body),
            Statement::IfStatement(branch) => return self.branch(branch),
            Statement::ReturnStatement(answer) => {
                self.returns(answer.argument.as_ref(), answer.span.start);
                return Flow::Returned;
            }
            Statement::ThrowStatement(thrown) => {
                self.value(&thrown.argument);
                return Flow::Returned;
            }
            Statement::BreakStatement(_) | Statement::ContinueStatement(_) => return Flow::Left,
            Statement::TryStatement(tried) => return self.tries(tried),
            Statement::ForOfStatement(each) => self.each(each),
            Statement::ForInStatement(each) => {
                self.value(&each.right);
                return self.turns(each.span, &each.body);
            }
            Statement::WhileStatement(looped) => {
                let test = self.value(&looped.test);
                if test.own && test.truth() == Some(false) {
                    self.skip(looped.span, looped.span);
                    return Flow::Next;
                }
                return self.turns(looped.span, &looped.body);
            }
            Statement::DoWhileStatement(looped) => return self.turns(looped.span, &looped.body),
            Statement::ForStatement(looped) => {
                match &looped.init {
                    Some(ForStatementInit::VariableDeclaration(variables)) => self.variables(variables),
                    Some(init) => drop(init.as_expression().map(|init| self.value(init))),
                    None => {}
                }
                let test = looped
                    .test
                    .as_ref()
                    .map_or_else(Value::unknown, |test| self.value(test));
                if test.own && test.truth() == Some(false) {
                    self.skip(looped.span, looped.span);
                    return Flow::Next;
                }
                return self.turns(looped.span, &looped.body);
            }
            Statement::SwitchStatement(cases) => return self.cases(cases),
            Statement::LabeledStatement(labeled) => return self.statement(&labeled.body),
            _ => {}
        }
        Flow::Next
    }

    fn variables(&mut self, variables: &'b VariableDeclaration<'b>) {
        for each in &variables.declarations {
            let value = match &each.init {
                Some(init) => self.value(init),
                None => Value::empty(Empty::Undefined, false),
            };
            self.bind(&each.id, value);
        }
    }

    pub(super) fn returns(&mut self, answer: Option<&'b Expression<'b>>, start: u32) {
        let value = answer.map_or_else(|| Value::empty(Empty::Undefined, false), |answer| self.value(answer));
        if self.inner > 0 {
            return;
        }
        if answer.is_some_and(|answer| claims::claims(answer, self)) {
            self.note(What::Claimed, start);
        }
        let stands_in = value.own || self.because || self.is_clause || (self.is_after_clause && self.ways.is_empty());
        let value = Value {
            own: stands_in,
            ..value
        };
        if let Some(empty) = value.own_empty().cloned() {
            self.note(What::Returned(empty), start);
        }
    }

    /// The body of a loop that may run any number of times.
    fn turns(&mut self, looped: Span, body: &'b Statement<'b>) -> Flow {
        let before = self.known.clone();
        self.loops += 1;
        self.maybe(looped.start, 0, |run| run.statement(body));
        self.loops -= 1;
        self.join(&before);
        if self.has_thrown { Flow::Returned } else { Flow::Next }
    }

    fn each(&mut self, each: &'b ForOfStatement<'b>) {
        let list = self.value(&each.right);
        if list.own && list.is_list() {
            self.skip(each.span, each.right.span());
        } else if list.own && list.truth() == Some(false) {
            self.has_thrown = true;
        } else {
            self.turns(each.span, &each.body);
        }
    }

    fn cases(&mut self, cases: &'b SwitchStatement<'b>) -> Flow {
        self.value(&cases.discriminant);
        let before = self.known.clone();
        for (way, case) in cases.cases.iter().enumerate() {
            self.known.clone_from(&before);
            self.maybe(cases.span.start, way as u8, |run| run.statements(&case.consequent));
        }
        self.join(&before);
        Flow::Next
    }

    fn tries(&mut self, tried: &'b TryStatement<'b>) -> Flow {
        let mut flow = Flow::Next;
        if let Site::Clause { tried: own, read } = *self.site
            && own == tried.span
        {
            self.fails(tried.block.span, read);
            if let Some(handler) = &tried.handler {
                self.is_clause = true;
                flow = self.statements(&handler.body.body);
                self.is_clause = false;
                self.is_after_clause = flow == Flow::Next && self.gives_answer(tried.block.span);
            }
        } else {
            let before = self.known.clone();
            flow = self.maybe_block(tried);
            if let Some(handler) = &tried.handler {
                let has_failed_before = self.has_thrown;
                self.has_thrown = false;
                let after = std::mem::replace(&mut self.known, before);
                let caught = self.maybe(tried.span.start, 1, |run| run.statements(&handler.body.body));
                match (has_failed_before, caught) {
                    (true, _) => flow = caught,
                    (false, Flow::Next) => {
                        self.join(&after);
                        flow = Flow::Next;
                    }
                    (false, _) => self.known = after,
                }
            }
        }
        if let Some(last) = &tried.finalizer {
            self.statements(&last.body);
        }
        flow
    }

    /// What comes after an early answer inside the block is still looked at, so the block keeps its mark.
    fn maybe_block(&mut self, tried: &'b TryStatement<'b>) -> Flow {
        self.ways.push((tried.span.start, 0));
        let flow = self.statements(&tried.block.body);
        self.ways.pop();
        flow
    }

    /// The names that a block writes to, with where the statement that does so ends.
    fn written(&self, block: Span) -> impl Iterator<Item = (SymbolId, u32)> {
        let nodes = self.nodes;
        nodes.within(block).filter_map(|(id, kind)| {
            let AstKind::IdentifierReference(name) = kind else {
                return None;
            };
            let scoping = nodes.semantic.scoping();
            let is_set = name
                .reference_id
                .get()
                .is_some_and(|id| scoping.get_reference(id).is_write());
            let mut above = nodes.semantic.nodes().ancestors(id).map(|above| above.kind());
            let line = above.find(|kind| matches!(kind, AstKind::ExpressionStatement(_)))?;
            nodes
                .symbol(name)
                .filter(|_| is_set)
                .map(|symbol| (symbol, line.span().end))
        })
    }

    /// The read in the block fails: what the block would have set keeps the empty value from before.
    /// What it has set before that read keeps its value.
    fn fails(&mut self, block: Span, read: Span) {
        self.has_failed = true;
        let done: Vec<SymbolId> = self
            .written(block)
            .filter(|(_, end)| *end <= read.start)
            .map(|(name, _)| name)
            .collect();
        let filled: Vec<SymbolId> = self
            .nodes
            .within(block)
            .filter_map(|(_, kind)| match kind {
                AstKind::IdentifierReference(name) => {
                    let scoping = self.nodes.semantic.scoping();
                    let is_set = name
                        .reference_id
                        .get()
                        .is_some_and(|id| scoping.get_reference(id).is_write());
                    let is_filled = self
                        .nodes
                        .text(Span::new(name.span.end, block.end))
                        .starts_with(".push(");
                    self.nodes.symbol(name).filter(|_| is_set || is_filled)
                }
                _ => None,
            })
            .collect();
        for symbol in filled {
            if done.contains(&symbol) {
                self.known.insert(symbol, Value::unknown());
            } else if let Some(value) = self.known.get_mut(&symbol) {
                value.own = matches!(value.kind, Kind::Empty(_));
            }
        }
    }
}

/// The code can leave the function or the turn of the loop.
pub(super) fn can_leave(run: &Run, statement: &Statement) -> bool {
    let span = statement.span();
    let mut within = run.nodes.within(span);
    within.any(|(id, kind)| {
        let leaves = matches!(
            kind,
            AstKind::ReturnStatement(_)
                | AstKind::ThrowStatement(_)
                | AstKind::ContinueStatement(_)
                | AstKind::BreakStatement(_)
        );
        leaves
            && run.nodes.function(id).is_none_or(|around| {
                let around = run.nodes.semantic.nodes().kind(around).span();
                around.contains_inclusive(span)
            })
    })
}
