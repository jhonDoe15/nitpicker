use super::quiet::{Caught, is_quiet, is_quiet_call};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use oxc_span::GetSpan;

const MAX_NAMES: usize = 4;

pub fn is_only_told<'w>(world: &World<'w>, name: Name<'w>, after: u32) -> bool {
    let is_returned = name.uses().into_iter().any(|used| {
        used.span().start >= after
            && used
                .ancestors()
                .any(|above| matches!(above.kind(), AstKind::ReturnStatement(_)))
    });
    !is_returned && are_quiet(world, name, after, 0)
}

fn are_quiet<'w>(world: &World<'w>, name: Name<'w>, after: u32, depth: usize) -> bool {
    let read = |used: &At<'w>| {
        let is_target = matches!(used.parent().kind(),
            AstKind::AssignmentExpression(it) if it.left.span() == used.span());
        used.span().start >= after && !is_target
    };
    name.uses()
        .into_iter()
        .filter(read)
        .all(|used| quiet_from(world, used, depth))
}

pub fn ends_after<'w>(world: &World<'w>, name: Name<'w>, after: u32) -> bool {
    are_quiet(world, name, after, 0)
}

pub fn ends_quietly<'w>(world: &World<'w>, value: At<'w>) -> bool {
    quiet_from(world, value, 0)
}

fn quiet_from<'w>(world: &World<'w>, value: At<'w>, depth: usize) -> bool {
    let mut at = value;
    while world.step(1) {
        let above = at.up();
        match above.kind() {
            AstKind::ExpressionStatement(_) | AstKind::ReturnStatement(_) => {
                match above.function().filter(|function| is_callback(*function)) {
                    Some(function) if matches!(above.kind(), AstKind::ReturnStatement(_)) => at = function.up(),
                    _ => return true,
                }
            }
            AstKind::ArrowFunctionExpression(_) => {
                if !is_callback(above) {
                    return true;
                }
                at = above.up();
            }
            AstKind::VariableDeclarator(it) => {
                return depth < MAX_NAMES
                    && it.id.get_binding_identifiers().into_iter().all(|bound| {
                        above
                            .to(bound)
                            .name()
                            .is_some_and(|name| are_quiet(world, name, 0, depth + 1))
                    });
            }
            AstKind::IfStatement(it) if above.to(&it.test).holds(at) => {
                let mut caught = Caught::default();
                let other = it.alternate.as_ref().map(|other| above.to(other));
                return [Some(above.to(&it.consequent)), other]
                    .into_iter()
                    .flatten()
                    .all(|branch| is_quiet(world, branch, &mut caught, 0));
            }
            AstKind::CallExpression(_) => {
                let is_argument = above.arguments().iter().any(|argument| argument.holds(at));
                if !is_argument && above.called() == "then" && !is_quiet_then(world, above) {
                    return false;
                }
                if !is_argument || above.text().starts_with("Promise.") {
                    at = above;
                } else {
                    return is_quiet_call(world, above, 0);
                }
            }
            AstKind::ObjectProperty(it)
                if it.key.is_specific_static_name("itemIdentifier")
                    || it.key.is_specific_static_name("batchItemFailures") =>
            {
                return false;
            }
            AstKind::AwaitExpression(_)
            | AstKind::StaticMemberExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ObjectProperty(_)
            | AstKind::ArrayExpression(_)
            | AstKind::SpreadElement(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::UnaryExpression(_)
            | AstKind::BinaryExpression(_)
            | AstKind::LogicalExpression(_)
            | AstKind::ConditionalExpression(_) => at = above,
            _ => return false,
        }
    }
    false
}

fn is_quiet_then<'w>(world: &World<'w>, then: At<'w>) -> bool {
    then.arguments().into_iter().all(|given| {
        let mut caught = Caught::default();
        match given.body() {
            Some(body) => is_quiet(world, body, &mut caught, 0),
            None => !given.is_function(),
        }
    })
}

fn is_callback(function: At) -> bool {
    let above = function.up();
    matches!(above.kind(), AstKind::CallExpression(_)) && above.arguments().contains(&function)
}
