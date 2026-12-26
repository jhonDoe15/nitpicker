//! Writes to the variables that control a loop from inside the loop.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use std::collections::HashSet;

const SWITCH_BRANCHES: &[&str] = &["SwitchArrowBranch", "SwitchFallthroughBranch"];
const LOOPS: &[&str] = &["ForStatement", "ForeachStatement", "WhileStatement", "DoStatement"];

fn written(ctx: &Ctx, usage: u32) -> bool {
    ctx.text(usage, "AccessType") == "WRITE"
}

fn assignment_operator(ctx: &Ctx, usage: u32) -> Option<String> {
    let parent = ctx
        .parent(usage)
        .filter(|parent| ctx.is(*parent, "AssignmentExpression"))?;
    Some(ctx.text(parent, "Operator"))
}

fn strictly_written(ctx: &Ctx, usage: u32) -> bool {
    let first = ctx.parent(usage).and_then(|parent| ctx.nth(parent, 0)) == Some(usage);
    first && assignment_operator(ctx, usage).is_some_and(|operator| operator == "=")
}

fn read_and_written(ctx: &Ctx, usage: u32) -> bool {
    written(ctx, usage) && assignment_operator(ctx, usage).is_none_or(|operator| operator != "=")
}

fn foreach(ctx: &Ctx, out: &mut Vec<Hit>) {
    let behavior = ctx.property("foreachReassign").unwrap_or("deny").trim();
    if behavior == "allow" {
        return;
    }
    for &statement in ctx.all("ForeachStatement") {
        let Some(variable) = ctx
            .kid(statement, "LocalVariableDeclaration")
            .and_then(|declaration| ctx.kid(declaration, "VariableDeclarator"))
            .and_then(|declarator| ctx.kid(declarator, "VariableId"))
        else {
            continue;
        };
        let name = ctx.text(variable, "Name");
        let mut ignore_next = behavior == "firstOnly";
        for &usage in ctx.usages().of_variable(variable) {
            if ignore_next || !written(ctx, usage) {
                ignore_next = false;
            } else {
                out.push(hit_with(usage, &[&name]));
            }
        }
    }
}

fn loop_variables(ctx: &Ctx, statement: u32) -> Vec<u32> {
    ctx.kid(statement, "ForInit")
        .and_then(|init| ctx.nth(init, 0))
        .filter(|init| ctx.is(*init, "LocalVariableDeclaration"))
        .map_or_default(|declaration| {
            ctx.kids_named(declaration, "VariableDeclarator")
                .filter_map(|declarator| ctx.kid(declarator, "VariableId"))
                .collect()
        })
}

/// Every write to a variable of the loop outside its update is reported.
fn denied(ctx: &Ctx, statement: u32, out: &mut Vec<Hit>) {
    let update = ctx.kid(statement, "ForUpdate");
    for variable in loop_variables(ctx, statement) {
        let name = ctx.text(variable, "Name");
        for &usage in ctx.usages().of_variable(variable) {
            let nearest = ctx.ancestors(usage).find(|at| ctx.is(*at, "ForUpdate"));
            if written(ctx, usage) && !(update.is_some() && nearest == update) {
                out.push(hit_with(usage, &[&name]));
            }
        }
    }
}

/// Only skips are allowed: writes that build on the old value, where nothing decides whether they run.
fn only_skips(ctx: &Ctx, statement: u32, out: &mut Vec<Hit>) {
    let variables = loop_variables(ctx, statement);
    let labels = ctx
        .ancestors(statement)
        .take_while(|at| ctx.is(*at, "LabeledStatement"));
    let roam = Roam {
        ctx,
        names: variables.iter().map(|variable| ctx.text(*variable, "Name")).collect(),
        labels: labels.map(|at| ctx.text(at, "Label")).collect(),
    };
    if let Some(body) = ctx.kids(statement).last().copied() {
        roam.node(&mut Flow::default(), body, out);
    }
}

pub fn avoid_reassigning_loop_variables(ctx: &Ctx, out: &mut Vec<Hit>) {
    foreach(ctx, out);
    let check = match ctx.property("forReassign").unwrap_or("deny").trim() {
        "allow" => return,
        "deny" => denied,
        _ => only_skips,
    };
    for &statement in ctx.all("ForStatement") {
        check(ctx, statement, out);
    }
}

struct Roam<'r, 'm, 'a, 't> {
    ctx: &'r Ctx<'m, 'a, 't>,
    names: HashSet<String>,
    labels: HashSet<String>,
}

#[derive(Default)]
struct Flow {
    guarded: bool,
    may_exit: bool,
    break_hidden: bool,
    continue_hidden: bool,
}

impl Flow {
    fn copy(&self, guarded: bool, break_hidden: bool, continue_hidden: bool) -> Flow {
        Flow {
            guarded,
            may_exit: false,
            break_hidden,
            continue_hidden,
        }
    }
}

impl Roam<'_, '_, '_, '_> {
    fn node(&self, flow: &mut Flow, node: u32, out: &mut Vec<Hit>) -> bool {
        let ctx = self.ctx;
        let statements = if ctx.is(node, "Block") {
            ctx.kids(node).to_vec()
        } else {
            vec![node]
        };
        self.statements(flow, &statements, out)
    }

    fn exits(&self, label: &str, hidden: bool) -> bool {
        !label.is_empty() && self.labels.contains(label) || !hidden
    }

    fn statements(&self, flow: &mut Flow, statements: &[u32], out: &mut Vec<Hit>) -> bool {
        let ctx = self.ctx;
        for &statement in statements {
            match ctx.name(statement) {
                "ThrowStatement" | "ReturnStatement" => return true,
                "BreakStatement" => return self.exits(&ctx.text(statement, "Label"), flow.break_hidden),
                "ContinueStatement" => return self.exits(&ctx.text(statement, "Label"), flow.continue_hidden),
                name if LOOPS.contains(&name) => self.inner_loop(flow, statement, out),
                "SwitchStatement" => self.switch(flow, statement, out),
                "IfStatement" => self.if_statement(flow, statement, out),
                _ if ctx.is_expression(statement) => self.check(flow, statement, out),
                "LocalClassStatement" => {}
                _ => flow.may_exit |= self.statements(flow, ctx.kids(statement), out),
            }
        }
        flow.may_exit
    }

    fn inner_loop(&self, flow: &mut Flow, statement: u32, out: &mut Vec<Hit>) {
        let ctx = self.ctx;
        let body = if ctx.is(statement, "DoStatement") {
            ctx.nth(statement, 0)
        } else {
            ctx.kids(statement).last().copied()
        };
        for &kid in ctx.kids(statement) {
            if Some(kid) != body {
                self.check(flow, kid, out);
            }
        }
        let mut inner = flow.copy(true, true, true);
        flow.may_exit |= body.is_some_and(|body| self.node(&mut inner, body, out));
    }

    fn switch(&self, flow: &mut Flow, statement: u32, out: &mut Vec<Hit>) {
        let ctx = self.ctx;
        if let Some(tested) = ctx.nth(statement, 0) {
            self.check(flow, tested, out);
        }
        let mut branches = ctx.kids(statement).to_vec();
        branches.retain(|kid| SWITCH_BRANCHES.contains(&ctx.name(*kid)));
        let mut inner = flow.copy(true, true, false);
        flow.may_exit |= self.statements(&mut inner, &branches, out);
    }

    fn if_statement(&self, flow: &mut Flow, statement: u32, out: &mut Vec<Hit>) {
        let ctx = self.ctx;
        if let Some(condition) = ctx.nth(statement, 0) {
            self.check(flow, condition, out);
        }
        for (at, guarded) in [(1, true), (2, flow.guarded)] {
            if let Some(branch) = ctx.nth(statement, at) {
                let mut inner = flow.copy(guarded, flow.break_hidden, flow.continue_hidden);
                flow.may_exit |= self.node(&mut inner, branch, out);
            }
        }
    }

    fn check(&self, flow: &Flow, node: u32, out: &mut Vec<Hit>) {
        let ctx = self.ctx;
        let only_write = flow.guarded || flow.may_exit;
        for at in ctx.descendants(node) {
            if !matches!(ctx.name(at), "VariableAccess" | "FieldAccess") {
                continue;
            }
            let name = ctx.text(at, "Name");
            if !self.names.contains(&name) {
                continue;
            }
            let reported = if only_write {
                strictly_written(ctx, at)
            } else {
                read_and_written(ctx, at)
            };
            if reported {
                out.push(hit_with(at, &[&name]));
            }
        }
    }
}
