//! Which code of a function runs after a wait, and which runs many times.
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

/// The waits and loops of one function, to tell what happens after a wait.
pub struct Order<'w> {
    waits: Vec<At<'w>>,
    loops: Vec<At<'w>>,
}

impl<'w> Order<'w> {
    pub fn of(region: At<'w>) -> Order<'w> {
        let own: Vec<At<'w>> = region.own().collect();
        let waits: Vec<At<'w>> = own.iter().copied().filter(|at| is_wait(*at)).collect();
        let loops = own.into_iter().filter(|at| at.is_loop() && waits.iter().any(|wait| at.holds(*wait))).collect();
        Order { waits, loops }
    }

    /// A loop that only tries again after a failure is none: its first turn is the work.
    pub fn is_looped(&self, world: &World<'w>, call: At<'w>) -> bool {
        self.loops.iter().any(|around| {
            around.holds(call)
                && !(is_tried(call, *around) && world.is_retry(call, *around))
                && !takes_first(call, *around)
        })
    }

    pub fn is_late(&self, call: At) -> bool {
        self.waits.iter().any(|wait| !wait.is_loop() && wait.span().end < call.span().end)
    }
}

pub fn is_wait(at: At) -> bool {
    match at.kind() {
        AstKind::AwaitExpression(_) => true,
        AstKind::ForOfStatement(it) => it.r#await,
        _ => false,
    }
}

/// Whether a failure of the call goes on with the next turn of the loop.
fn is_tried(call: At, around: At) -> bool {
    call.ancestors().take_while(|above| *above != around).any(|above| {
        matches!(above.kind(), AstKind::TryStatement(it) if it.handler.is_some() && above.to(&*it.block).holds(call))
    })
}

/// `for (const model of models) { try { return await ask(model); } catch {} }`: only a failure leads to the next turn.
fn takes_first(call: At, around: At) -> bool {
    static TRIES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)attempt|retr[iy]|\btries\b|provider|model|fallback|candidate").expect("pattern")
    });
    let is_exit = |at: &At| matches!(at.kind(), AstKind::ReturnStatement(_) | AstKind::BreakStatement(_));
    let is_plain = |at: At| {
        at.ancestors().take_while(|above| *above != around).all(|above| {
            let goes_on = above.is_loop() && !(above.holds(call) && matches!(at.kind(), AstKind::ReturnStatement(_)));
            !goes_on
                && !matches!(
                    above.kind(),
                    AstKind::IfStatement(_) | AstKind::CatchClause(_) | AstKind::SwitchStatement(_)
                )
        })
    };
    let mut exits = around.own().filter(is_exit).filter(|at| at.span().end > call.span().start).peekable();
    if exits.peek().is_none() {
        return false;
    }
    let is_next = |at: At| matches!(at.kind(), AstKind::ContinueStatement(_)) && at.span().start > call.span().end;
    let is_failure =
        |at: At| at.ancestors().any(|above| matches!(above.kind(), AstKind::CatchClause(_)) && around.holds(above));
    if around.own().any(|at| is_next(at) && !is_failure(at)) {
        return false;
    }
    let head = around.text().split('{').next().unwrap_or_default();
    TRIES.is_match(head) || exits.any(|exit| exit.holds(call) || is_plain(exit))
}
