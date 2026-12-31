use super::quiet::{Caught, is_quiet, is_quiet_call};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use oxc_span::GetSpan;

const MAX_NAMES: usize = 4;

fn uses_after<'w>(name: Name<'w>, after: u32) -> Vec<At<'w>> {
    let read = |used: &At<'w>| {
        let is_target = matches!(used.parent().kind(),
            AstKind::AssignmentExpression(it) if it.left.span() == used.span());
        used.span().start >= after && !is_target
    };
    name.uses().into_iter().filter(read).collect()
}

fn are_quiet<'w>(world: &World<'w>, used: Vec<At<'w>>, depth: usize) -> bool {
    used.into_iter().all(|used| quiet_from(world, used, depth))
}

pub fn is_only_told<'w>(world: &World<'w>, name: Name<'w>, after: u32) -> bool {
    let used = uses_after(name, after);
    let is_returned = used.iter().any(|used| {
        used.ancestors()
            .any(|above| matches!(above.kind(), AstKind::ReturnStatement(_)))
    });
    !is_returned && are_quiet(world, used, 0)
}

pub fn ends_after<'w>(world: &World<'w>, name: Name<'w>, after: u32) -> bool {
    are_quiet(world, uses_after(name, after), 0)
}

pub fn ends_quietly<'w>(world: &World<'w>, value: At<'w>) -> bool {
    quiet_from(world, value, 0)
}

enum Step<'w> {
    To(At<'w>),
    End(bool),
}

fn quiet_from<'w>(world: &World<'w>, value: At<'w>, depth: usize) -> bool {
    let mut at = value;
    while world.step(1) {
        match step(world, at, depth) {
            Step::To(next) => at = next,
            Step::End(answer) => return answer,
        }
    }
    false
}

fn is_quiet_declared<'w>(world: &World<'w>, declarator: At<'w>, depth: usize) -> bool {
    let AstKind::VariableDeclarator(it) = declarator.kind() else {
        return false;
    };
    depth < MAX_NAMES
        && it.id.get_binding_identifiers().into_iter().all(|bound| {
            declarator
                .to(bound)
                .name()
                .is_some_and(|name| are_quiet(world, uses_after(name, 0), depth + 1))
        })
}

fn are_quiet_branches<'w>(world: &World<'w>, branch: At<'w>) -> bool {
    let AstKind::IfStatement(it) = branch.kind() else {
        return false;
    };
    let mut caught = Caught::default();
    let other = it.alternate.as_ref().map(|other| branch.to(other));
    [Some(branch.to(&it.consequent)), other]
        .into_iter()
        .flatten()
        .all(|taken| is_quiet(world, taken, &mut caught))
}

fn returned(statement: At<'_>) -> Step<'_> {
    let is_return = matches!(statement.kind(), AstKind::ReturnStatement(_));
    match statement.function().filter(|function| is_callback(*function)) {
        Some(function) if is_return => Step::To(function.up()),
        _ => Step::End(true),
    }
}

fn given<'w>(world: &World<'w>, call: At<'w>, at: At<'w>) -> Step<'w> {
    let is_argument = call.arguments().iter().any(|argument| argument.holds(at));
    if !is_argument && call.called() == "then" && !is_quiet_then(world, call) {
        Step::End(false)
    } else if !is_argument || call.text().starts_with("Promise.") {
        Step::To(call)
    } else {
        Step::End(is_quiet_call(world, call, 0))
    }
}

fn carries(kind: AstKind) -> bool {
    match kind {
        AstKind::ObjectProperty(it) => {
            !it.key.is_specific_static_name("itemIdentifier") && !it.key.is_specific_static_name("batchItemFailures")
        }
        AstKind::AwaitExpression(_)
        | AstKind::StaticMemberExpression(_)
        | AstKind::ComputedMemberExpression(_)
        | AstKind::ObjectExpression(_)
        | AstKind::ArrayExpression(_)
        | AstKind::SpreadElement(_)
        | AstKind::TemplateLiteral(_)
        | AstKind::UnaryExpression(_)
        | AstKind::BinaryExpression(_)
        | AstKind::LogicalExpression(_)
        | AstKind::ConditionalExpression(_) => true,
        _ => false,
    }
}

fn step<'w>(world: &World<'w>, at: At<'w>, depth: usize) -> Step<'w> {
    let above = at.up();
    match above.kind() {
        AstKind::ExpressionStatement(_) | AstKind::ReturnStatement(_) => returned(above),
        AstKind::ArrowFunctionExpression(_) if is_callback(above) => Step::To(above.up()),
        AstKind::ArrowFunctionExpression(_) => Step::End(true),
        AstKind::VariableDeclarator(_) => Step::End(is_quiet_declared(world, above, depth)),
        AstKind::IfStatement(it) if above.to(&it.test).holds(at) => Step::End(are_quiet_branches(world, above)),
        AstKind::CallExpression(_) => given(world, above, at),
        kind if carries(kind) => Step::To(above),
        _ => Step::End(false),
    }
}

fn is_quiet_then<'w>(world: &World<'w>, then: At<'w>) -> bool {
    then.arguments().into_iter().all(|given| {
        let mut caught = Caught::default();
        match given.body() {
            Some(body) => is_quiet(world, body, &mut caught),
            None => !given.is_function(),
        }
    })
}

fn is_callback(function: At) -> bool {
    let above = function.up();
    matches!(above.kind(), AstKind::CallExpression(_)) && above.arguments().contains(&function)
}
