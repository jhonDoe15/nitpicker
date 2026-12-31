//! Rules about return statements: those that add nothing, and more than one in a method.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::{hit, hit_with};

const CFG_LIMITS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "Initializer",
    "LambdaExpression",
];
const STATEMENTS: &[&str] = &[
    "Block",
    "EmptyStatement",
    "ExpressionStatement",
    "LocalVariableDeclaration",
    "LocalClassStatement",
    "IfStatement",
    "WhileStatement",
    "DoStatement",
    "ForStatement",
    "ForeachStatement",
    "SwitchStatement",
    "BreakStatement",
    "ContinueStatement",
    "ReturnStatement",
    "ThrowStatement",
    "SynchronizedStatement",
    "TryStatement",
    "LabeledStatement",
    "YieldStatement",
    "AssertStatement",
    "ExplicitConstructorInvocation",
];
const LOOPS: &[&str] = &["WhileStatement", "DoStatement", "ForStatement", "ForeachStatement"];

fn last_child(ctx: &Ctx, id: u32) -> bool {
    ctx.parent(id)
        .is_some_and(|parent| ctx.kids(parent).last() == Some(&id))
}

fn switch_expression_branch(ctx: &Ctx, branch: u32) -> bool {
    ctx.parent(branch)
        .is_some_and(|switch| ctx.is(switch, "SwitchExpression"))
}

fn last_statement_of_parent(ctx: &Ctx, statement: u32) -> bool {
    let Some(parent) = ctx.parent(statement) else {
        return false;
    };
    if last_child(ctx, statement) {
        return match ctx.name(parent) {
            "SwitchArrowBranch" => !switch_expression_branch(ctx, parent),
            "SwitchFallthroughBranch" => last_child(ctx, parent) && !switch_expression_branch(ctx, parent),
            name => !LOOPS.contains(&name),
        };
    }
    matches!(ctx.name(parent), "IfStatement" | "TryStatement")
}

pub fn unnecessary_return(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &statement in ctx.all("ReturnStatement") {
        if !ctx.kids(statement).is_empty() {
            continue;
        }
        let mut chain = std::iter::once(statement).chain(ctx.ancestors(statement));
        let all_last = chain
            .by_ref()
            .take_while(|at| !CFG_LIMITS.contains(&ctx.name(*at)))
            .filter(|at| STATEMENTS.contains(&ctx.name(*at)))
            .all(|at| last_statement_of_parent(ctx, at));
        if all_last {
            out.push(hit(statement));
        }
    }
}

/// PMD `isLocalVariable`: declared by a local variable declaration that is neither a resource nor a for-each header.
pub fn is_local_variable(ctx: &Ctx, variable: u32) -> bool {
    let mut up = ctx.ancestors(variable);
    let (_, declaration, owner) = (up.next(), up.next(), up.next());
    declaration.is_some_and(|at| ctx.is(at, "LocalVariableDeclaration"))
        && !owner.is_some_and(|at| matches!(ctx.name(at), "Resource" | "ForeachStatement"))
}

pub fn unnecessary_local_before_return(ctx: &Ctx, out: &mut Vec<Hit>) {
    let order_matters = ctx.property_flag("statementOrderMatters", true);
    for &statement in ctx.all("ReturnStatement") {
        let Some(access) = ctx.nth(statement, 0).filter(|expr| ctx.is(*expr, "VariableAccess")) else {
            continue;
        };
        let Some(variable) = ctx.usages().declaration(access) else {
            continue;
        };
        if !ctx.is(variable, "VariableId") || !is_local_variable(ctx, variable) {
            continue;
        }
        let Some(declaration) = ctx
            .ancestors(variable)
            .find(|at| ctx.is(*at, "LocalVariableDeclaration"))
        else {
            continue;
        };
        if !ctx.annotations(declaration).is_empty() || ctx.usages().of_variable(variable).len() != 1 {
            continue;
        }
        let next = ctx.parent(declaration).and_then(|parent| {
            let kids = ctx.kids(parent);
            kids.iter()
                .position(|kid| *kid == declaration)
                .and_then(|at| kids.get(at + 1).copied())
        });
        if !order_matters || next == Some(statement) {
            out.push(hit_with(variable, &[&ctx.text(variable, "Name")]));
        }
    }
}

pub fn only_one_return(ctx: &Ctx, out: &mut Vec<Hit>) {
    for body in ctx
        .all("MethodDeclaration")
        .iter()
        .filter_map(|method| ctx.kid(*method, "Block"))
    {
        let mut returns = ctx.descendants(body);
        returns.retain(|node| ctx.is(*node, "ReturnStatement"));
        returns.pop();
        out.extend(returns.into_iter().map(hit));
    }
}
