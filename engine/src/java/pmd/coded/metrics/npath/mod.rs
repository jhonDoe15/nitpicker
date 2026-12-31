//! PMD's `NPathComplexityRule`: the number of paths from the start of a body to its ends.
mod conditions;
mod labels;
mod loops;
mod points;
mod statements;

use super::{Limit, executable_hit, executables, limit, sums};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use points::{Points, State};

const LEVEL: Limit = ("reportLevel", 200);
pub const LIMITS: &[Limit] = &[LEVEL];

struct Paths<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    /// The decisions in and below each node: an expression without one leaves the paths as they are.
    decisions: &'c [i64],
    points: Points,
}

pub fn npath_complexity(ctx: &Ctx, out: &mut Vec<Hit>) {
    let level = limit(ctx, LEVEL);
    let decisions = sums(ctx, |node| i64::from(conditions::decides(ctx, node)), |_| false);
    for executable in executables(ctx) {
        let paths = match ctx.kid(executable, "Block") {
            Some(body) => count(ctx, &decisions, body),
            None => 1,
        };
        if paths >= level {
            out.push(executable_hit(
                ctx,
                executable,
                &[&paths.to_string(), &level.to_string()],
            ));
        }
    }
}

fn count(ctx: &Ctx, decisions: &[i64], body: u32) -> i64 {
    let mut paths = Paths {
        ctx,
        decisions,
        points: Points::default(),
    };
    let start = State::new(&mut paths.points);
    let end = paths.statement(body, start);
    paths.points.to_exit(&end)
}
