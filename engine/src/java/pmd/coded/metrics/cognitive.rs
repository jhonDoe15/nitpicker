//! PMD's `CognitiveComplexityRule` and the `CognitiveComplexityVisitor` it counts with.
use super::{Limit, executable_hit, executables, limit};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::unused::{Candidate, called, candidate};
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet};

const LEVEL: Limit = ("reportLevel", 15);
pub const LIMITS: &[Limit] = &[LEVEL];

pub fn cognitive_complexity(ctx: &Ctx, out: &mut Vec<Hit>) {
    let level = limit(ctx, LEVEL);
    let recursive = recursive_calls(ctx);
    for executable in executables(ctx) {
        let mut count = Count {
            ctx,
            recursive: &recursive,
            complexity: 0,
            nesting: 0,
            operator: None,
        };
        count.children(executable);
        if count.complexity >= level {
            let shown = [count.complexity.to_string(), level.to_string()];
            out.push(executable_hit(ctx, executable, &[&shown[0], &shown[1]]));
        }
    }
}

/// The calls that call a method they stand in. The methods around a counted one are on PMD's stack from the start, so
/// each of these counts wherever the count begins.
fn recursive_calls(ctx: &Ctx) -> HashSet<u32> {
    let mut candidates: HashMap<u32, Candidate> = HashMap::new();
    let mut is_recursive = |call: u32| {
        let name = ctx.method_name(call);
        let mut around = ctx
            .ancestors(call)
            .filter(|at| ctx.is(*at, "MethodDeclaration") && ctx.text(*at, "Name") == name)
            .peekable();
        if around.peek().is_none() {
            return false;
        }
        let Some((declaring, method)) = called(ctx, call) else {
            return around.any(|method| calls_unnamed_class(ctx, call, method));
        };
        around.any(|at| {
            let own = candidates.entry(at).or_insert_with(|| candidate(ctx, at));
            own.is(&declaring, &method)
        })
    };
    let calls = ctx.all("MethodCall").iter().copied();
    calls.filter(|call| is_recursive(*call)).collect()
}

/// Whether a call reaches a method of an implicit class, which has no name to resolve it by: the only method of the
/// class with this name that takes as many arguments, or the one that takes these types.
fn calls_unnamed_class(ctx: &Ctx, call: u32, method: u32) -> bool {
    let is_implicit = |class: &u32| ctx.is(*class, "ImplicitClassDeclaration");
    let Some(class) = ctx.enclosing_type(method).filter(is_implicit) else {
        return false;
    };
    let is_own = ctx
        .qualifier(call)
        .is_none_or(|qualifier| ctx.is(qualifier, "ThisExpression") && ctx.enclosing_type(call) == Some(class));
    let (name, given) = (ctx.method_name(call), ctx.arguments(call));
    let mut taking = ctx.declarations(class, "MethodDeclaration");
    taking.retain(|declared| ctx.text(*declared, "Name") == name && ctx.arity(*declared) == given.len() as i64);
    if taking.len() > 1 {
        let given: Vec<Option<Type>> = given.iter().map(|argument| erased_type(ctx, *argument)).collect();
        taking.retain(|declared| {
            let mut formals = ctx.formal_parameters(*declared);
            given.iter().all(|given| {
                let taken = formals.next().and_then(|formal| ctx.kid(formal, "VariableId"));
                given.is_some() && *given == taken.and_then(|id| erased_type(ctx, id))
            })
        });
    }
    is_own && taking == [method]
}

fn erased_type(ctx: &Ctx, node: u32) -> Option<Type> {
    ctx.type_of(node).map(|kind| kind.erased())
}

struct Count<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    recursive: &'c HashSet<u32>,
    complexity: i64,
    nesting: i64,
    operator: Option<&'static str>,
}

impl Count<'_, '_, '_, '_> {
    fn children(&mut self, node: u32) {
        for at in 0..self.ctx.kids(node).len() {
            self.node(self.ctx.kids(node)[at]);
        }
    }

    fn node(&mut self, node: u32) {
        let ctx = self.ctx;
        match ctx.name(node) {
            "IfStatement" => return self.conditional(node),
            "ForStatement"
            | "ForeachStatement"
            | "SwitchStatement"
            | "WhileStatement"
            | "CatchClause"
            | "DoStatement"
            | "ConditionalExpression" => {
                self.complexity += 1 + self.nesting;
                return self.nested(node);
            }
            "LambdaExpression" | "ClassBody" => return self.nested(node),
            "Block" => {
                for at in 0..ctx.kids(node).len() {
                    self.operator = None;
                    self.node(ctx.kids(node)[at]);
                }
                return;
            }
            "ContinueStatement" | "BreakStatement" if !ctx.text(node, "Label").is_empty() => self.complexity += 1,
            "InfixExpression" => match ctx.text(node, "Operator").as_str() {
                "&&" => self.boolean("&&"),
                "||" => self.boolean("||"),
                _ => {}
            },
            "UnaryExpression" if ctx.text(node, "Operator") == "!" => self.operator = None,
            "MethodCall" if self.recursive.contains(&node) => self.complexity += 1,
            _ => {}
        }
        self.children(node);
    }

    fn boolean(&mut self, operator: &'static str) {
        if self.operator != Some(operator) {
            self.complexity += 1;
            self.operator = Some(operator);
        }
    }

    fn nested(&mut self, node: u32) {
        self.nesting += 1;
        self.children(node);
        self.nesting -= 1;
    }

    /// An `if`: one after `else` adds nothing for itself, since the `else` before it counted.
    fn conditional(&mut self, node: u32) {
        let ctx = self.ctx;
        let parts = ctx.kids(node);
        if let Some(&condition) = parts.first() {
            self.node(condition);
        }
        let starts = !ctx.parent(node).is_some_and(|parent| ctx.is(parent, "IfStatement"));
        self.branch(parts.get(1).copied(), if starts { 1 + self.nesting } else { 0 }, starts);
        if let Some(&otherwise) = parts.get(2) {
            self.branch(Some(otherwise), 1, true);
        }
    }

    fn branch(&mut self, branch: Option<u32>, adds: i64, nests: bool) {
        self.complexity += adds;
        self.nesting += i64::from(nests);
        if let Some(branch) = branch {
            self.node(branch);
        }
        self.nesting -= i64::from(nests);
    }
}
