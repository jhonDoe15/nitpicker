//! Which code of a function runs many times.
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

/// The loops of one function that wait on each turn.
pub struct Order<'w> {
    loops: Vec<At<'w>>,
    /// Where the first wait ends.
    waited: Option<u32>,
}

impl<'w> Order<'w> {
    pub fn of(region: At<'w>) -> Order<'w> {
        let own: Vec<At<'w>> = region.own().collect();
        let waits: Vec<At<'w>> = own.iter().copied().filter(|at| is_wait(*at)).collect();
        let loops = own
            .into_iter()
            .filter(|at| at.is_loop() && waits.iter().any(|wait| at.holds(*wait)))
            .collect();
        Order {
            loops,
            waited: waits.iter().map(|wait| wait.span().end).min(),
        }
    }

    /// Whether this may run once the time is over: after a wait, or on a later turn.
    pub fn is_later(&self, at: At<'w>) -> bool {
        self.waited.is_some_and(|end| end <= at.span().start) || self.loops.iter().any(|around| around.holds(at))
    }

    /// A loop that only tries again after a failure is none: its first turn is the work.
    pub fn is_looped(&self, world: &World<'w>, call: At<'w>) -> bool {
        self.loops.iter().any(|around| {
            around.holds(call)
                && !(is_tried(call, *around) && world.is_retry(call, *around))
                && !takes_first(call, *around)
        })
    }
}

fn is_wait(at: At) -> bool {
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

/// `if (answer.stop_reason !== 'pause_turn') return answer;`: only an answer that was cut off leads to the next turn.
fn goes_on_when_paused(exit: At) -> bool {
    let test = exit.ancestors().find_map(|above| match above.kind() {
        AstKind::IfStatement(it) => Some(above.to(&it.test).text()),
        _ => None,
    });
    test.is_some_and(|test| test.contains("!=") && ["pause_turn", "max_tokens"].iter().any(|cut| test.contains(cut)))
}

/// `for (const model of models) { try { return await ask(model); } catch {} }`: only a failure leads to the next turn.
fn takes_first(call: At, around: At) -> bool {
    static TRIES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)attempt|retr[iy]|\btries\b|provider|model|fallback|candidate").expect("pattern")
    });
    /// The list of who else may be asked.
    static OTHERS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:provider|model|fallback|candidate)s\b").expect("pattern"));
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
    let exits: Vec<At> = around
        .own()
        .filter(is_exit)
        .filter(|at| at.span().end > call.span().start)
        .collect();
    if exits.iter().any(|exit| goes_on_when_paused(*exit)) {
        return true;
    }
    if exits.is_empty() {
        return false;
    }
    let head = around.text().split('{').next().unwrap_or_default();
    if matches!(around.kind(), AstKind::ForOfStatement(_) | AstKind::ForStatement(_)) && OTHERS.is_match(head) {
        return true;
    }
    let is_next = |at: At| matches!(at.kind(), AstKind::ContinueStatement(_)) && at.span().start > call.span().end;
    let is_failure = |at: At| {
        at.ancestors()
            .any(|above| matches!(above.kind(), AstKind::CatchClause(_)) && around.holds(above))
    };
    if around.own().any(|at| is_next(at) && !is_failure(at)) {
        return false;
    }
    TRIES.is_match(head) || exits.into_iter().any(|exit| exit.holds(call) || is_plain(exit))
}
