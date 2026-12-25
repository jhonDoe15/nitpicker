//! The statements that run, as far as that is certain.
mod calls;

use super::eval::Eval;
use super::steady::Kept;
use super::values::{Cause, State, Thrown, Val};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Declaration, ForOfStatement, ForStatementLeft, IfStatement, Statement, VariableDeclaration,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

enum Flow {
    Next,
    Returned(Val),
    /// `break`, which ends the loop, or `continue`.
    Left {
        is_over: bool,
    },
    /// Whether the code goes on depends on something else.
    Unsure,
}

impl<'m, 'b> Eval<'m, 'b> {
    /// A name that is set again later, or whose object changes, has no certain value.
    fn bind(&mut self, symbol: SymbolId, value: Val) {
        self.grown.remove(&symbol);
        let is_mutated = self.module.semantic.scoping().symbol_is_mutated(symbol);
        let known = match self.kept(symbol, &value) {
            _ if is_mutated => Val::unknown(),
            Kept::Same => value,
            Kept::Changes => Val::unknown(),
            Kept::Grows => {
                let is_filled = matches!(&value.state, State::List(entries) if !entries.is_empty());
                self.grown.insert(symbol, Val::of(State::Growing(is_filled)));
                Val::unknown()
            }
        };
        self.locals.insert(symbol, known);
    }

    fn declared(&mut self, declaration: &'b VariableDeclaration<'b>, server: &HashSet<SymbolId>) -> Result<(), Thrown> {
        for each in &declaration.declarations {
            let ids = each.id.get_binding_identifiers();
            if ids
                .iter()
                .any(|id| id.symbol_id.get().is_some_and(|symbol| server.contains(&symbol)))
            {
                continue;
            }
            let Some(init) = &each.init else { continue };
            let value = self.value(init)?;
            if let BindingPattern::BindingIdentifier(id) = &each.id
                && let Some(symbol) = id.symbol_id.get()
            {
                self.bind(symbol, value);
            }
        }
        Ok(())
    }

    /// The code can leave the function from here.
    fn returns(&self, span: Span) -> bool {
        self.module
            .within(span)
            .any(|(_, kind)| matches!(kind, AstKind::ReturnStatement(_)))
    }

    /// The code can leave the function or a loop from here.
    fn leaves(&self, span: Span) -> bool {
        let ends = |kind| matches!(kind, AstKind::BreakStatement(_) | AstKind::ContinueStatement(_));
        self.returns(span) || self.module.within(span).any(|(_, kind)| ends(kind))
    }

    /// The code can leave more than this loop or `switch`: a `continue` in a `switch` is for the loop around it.
    fn leaves_more(&self, statement: &Statement) -> bool {
        let is_switch = matches!(statement, Statement::SwitchStatement(_));
        self.returns(statement.span())
            || self.module.within(statement.span()).any(|(_, kind)| match kind {
                AstKind::BreakStatement(end) => end.label.is_some(),
                AstKind::ContinueStatement(end) => is_switch || end.label.is_some(),
                _ => false,
            })
    }

    fn branch(&mut self, branch: &'b IfStatement<'b>, server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        let test = self.value(&branch.test)?;
        let taken = match test.truth() {
            Some(true) => Some(&branch.consequent),
            Some(false) => branch.alternate.as_ref(),
            None if self.leaves(branch.span) => return Ok(Flow::Unsure),
            None => None,
        };
        match taken {
            Some(taken) => self
                .given(&test.causes, |eval| eval.statement(taken, server))
                .map_err(|thrown| thrown.under(&test.causes)),
            None => Ok(Flow::Next),
        }
    }

    /// `for (const name of ['A', 'B'])`, entry by entry while each is certain to be reached.
    fn each(&mut self, each: &'b ForOfStatement<'b>, after: Flow, server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        let list = self.value(&each.right)?;
        let holder = match &each.left {
            ForStatementLeft::VariableDeclaration(declared) => declared.declarations.first(),
            _ => None,
        };
        let symbol = holder
            .and_then(|holder| holder.id.get_binding_identifier())
            .and_then(|id| id.symbol_id.get());
        let (State::List(entries), Some(symbol)) = (list.state, symbol) else {
            return Ok(after);
        };
        for entry in entries {
            self.bind(symbol, entry);
            match self.statement(&each.body, server)? {
                Flow::Next | Flow::Left { is_over: false } => {}
                Flow::Left { is_over: true } => return Ok(Flow::Next),
                Flow::Returned(value) => return Ok(Flow::Returned(value)),
                Flow::Unsure => return Ok(after),
            }
        }
        Ok(Flow::Next)
    }

    fn statement(&mut self, statement: &'b Statement<'b>, server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        match statement {
            Statement::VariableDeclaration(declaration) => self.declared(declaration, server)?,
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(declaration) = &export.declaration {
                    self.declared(declaration, server)?;
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(expression) = export.declaration.as_expression() {
                    self.value(expression)?;
                }
            }
            Statement::ExpressionStatement(plain) => {
                self.value(&plain.expression)?;
            }
            Statement::ReturnStatement(left) => {
                let value = match &left.argument {
                    Some(argument) => self.value(argument)?,
                    None => Val::of(State::Undefined),
                };
                return Ok(Flow::Returned(value));
            }
            Statement::ThrowStatement(_) => return Err(Thrown(Vec::new())),
            Statement::BreakStatement(end) if end.label.is_none() => return Ok(Flow::Left { is_over: true }),
            Statement::ContinueStatement(end) if end.label.is_none() => return Ok(Flow::Left { is_over: false }),
            Statement::BreakStatement(_) | Statement::ContinueStatement(_) => return Ok(Flow::Unsure),
            Statement::BlockStatement(block) => return self.statements(&block.body, server),
            Statement::IfStatement(branch) => return self.branch(branch, server),
            Statement::ForOfStatement(each) => {
                let after = if self.leaves_more(statement) {
                    Flow::Unsure
                } else {
                    Flow::Next
                };
                return self.each(each, after, server);
            }
            Statement::TryStatement(attempt) => {
                let mut flow = self.statements(&attempt.block.body, server);
                if let (Err(_), Some(handler)) = (&flow, &attempt.handler) {
                    flow = self.statements(&handler.body.body, server);
                }
                if let Some(last) = &attempt.finalizer {
                    self.statements(&last.body, server)?;
                }
                return flow;
            }
            Statement::SwitchStatement(_)
            | Statement::LabeledStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
                if self.leaves_more(statement) =>
            {
                return Ok(Flow::Unsure);
            }
            _ => {}
        }
        Ok(Flow::Next)
    }

    fn statements(&mut self, statements: &'b [Statement<'b>], server: &HashSet<SymbolId>) -> Result<Flow, Thrown> {
        for statement in statements {
            match self.statement(statement, server)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    /// The variables without which loading the module throws, for each statement that does.
    pub fn load(mut self, server: &HashSet<SymbolId>) -> Vec<Vec<Cause>> {
        let mut crashes = Vec::new();
        for statement in &self.module.parsed.program.body {
            if let Err(Thrown(causes)) = self.statement(statement, server) {
                crashes.push(causes);
            }
        }
        crashes.retain(|causes| !causes.is_empty());
        crashes
    }
}
