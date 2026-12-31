use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;

fn exits(at: At) -> bool {
    match at.kind() {
        AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_) => true,
        AstKind::BlockStatement(block) => block.body.last().is_some_and(|last| exits(at.to(last))),
        _ => false,
    }
}

fn has_left(unit: At, region: At) -> bool {
    let mut below = region;
    for above in region.ancestors() {
        if above.holds(unit) {
            return false;
        }
        if let AstKind::IfStatement(it) = above.kind()
            && !above.to(&it.test).holds(below)
            && exits(below)
            && unit.span().start >= above.span().end
        {
            return true;
        }
        below = above;
    }
    false
}

pub fn apart(unit: At, region: At) -> bool {
    if has_left(unit, region) {
        return true;
    }
    let mut below = unit;
    for above in unit.ancestors() {
        if above.holds(region) {
            return match above.kind() {
                AstKind::IfStatement(it) => {
                    let other = it.alternate.as_ref().map(|other| above.to(other));
                    let consequent = above.to(&it.consequent);
                    other.is_some_and(|other| {
                        consequent.holds(unit) && other.holds(region) || other.holds(unit) && consequent.holds(region)
                    })
                }
                AstKind::SwitchStatement(_) => true,
                _ => false,
            };
        }
        match above.kind() {
            AstKind::CatchClause(_) => return true,
            AstKind::IfStatement(it) => {
                let is_test = above.to(&it.test).holds(below);
                if !is_test && exits(below) {
                    return true;
                }
            }
            _ => {}
        }
        below = above;
    }
    false
}
