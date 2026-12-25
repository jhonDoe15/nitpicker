//! Whether the same work is started again after a timeout.
use super::Follow;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use oxc_ast::ast::ForStatementInit;

/// Calls that take the next item of a list.
const TAKING: [&str; 9] = [
    "shift", "pop", "splice", "next", "dequeue", "take", "read", "poll", "receive",
];
const MAX_NAMES: usize = 60;

impl<'w> Follow<'_, 'w> {
    /// `Promise.allSettled([run()])` in a loop that ends with the first success.
    pub fn repeated(&mut self, call: At<'w>) {
        if let Some(around) = self.repeats(call) {
            self.after.again.get_or_insert(around);
        }
    }

    /// The loop around `at` in the same function, when each of its turns does the same work until it succeeds.
    pub fn repeats(&self, at: At<'w>) -> Option<At<'w>> {
        let around = at
            .ancestors()
            .take_while(|above| !above.is_function())
            .find(|above| above.is_loop())?;
        let work = self.followed_in(at);
        self.world.is_retry(work, around).then_some(around)
    }

    /// The part of a `try` that waits.
    fn followed_in(&self, at: At<'w>) -> At<'w> {
        match at.kind() {
            AstKind::TryStatement(it) => {
                let block = at.to(&*it.block);
                let waits = block
                    .own()
                    .filter(|inner| matches!(inner.kind(), AstKind::AwaitExpression(_)));
                let mut inside = waits.filter(|wait| self.world.wait(wait.awaited()).is_some());
                inside.next().unwrap_or(block)
            }
            _ => at,
        }
    }

    /// Whether a function calls itself again with what it was given.
    pub fn is_same_again(&self, value: At<'w>, function: At<'w>) -> bool {
        use crate::typescript::outlived_timeout::known::callee::Callee;
        let call = value.awaited();
        matches!(call.kind(), AstKind::CallExpression(_))
            && matches!(self.world.callee(call), Callee::Own(called) if called == function)
            && call.argument(0).is_some_and(|first| {
                let declared = first.name().map(super::super::world::at::Name::declaration);
                declared.is_none_or(|declared| function.parameters().first().is_some_and(|given| *given == declared))
            })
    }
}

impl<'w> World<'w> {
    /// Whether each turn of a loop does the same until it succeeds.
    pub fn is_retry(&self, work: At<'w>, around: At<'w>) -> bool {
        self.leaves_on_success(around) && !self.varies(work, around)
    }

    /// Whether a success ends the loop: a `return` or `break` outside of the handlers, or a test on something that the
    /// loop sets.
    fn leaves_on_success(&self, around: At<'w>) -> bool {
        let is_handled = |at: At<'w>| {
            at.ancestors()
                .take_while(|above| *above != around)
                .any(|above| matches!(above.kind(), AstKind::CatchClause(_)))
        };
        let is_inner = |at: At<'w>| {
            at.ancestors()
                .take_while(|above| *above != around)
                .any(|above| above.is_loop() || matches!(above.kind(), AstKind::SwitchStatement(_)))
        };
        let leaves = around.own().any(|at| match at.kind() {
            AstKind::ReturnStatement(_) => !is_handled(at),
            AstKind::BreakStatement(_) => !is_handled(at) && !is_inner(at),
            _ => false,
        });
        let test = match around.kind() {
            AstKind::WhileStatement(it) => Some(around.to(&it.test)),
            AstKind::DoWhileStatement(it) => Some(around.to(&it.test)),
            AstKind::ForStatement(it) => it.test.as_ref().map(|test| around.to(test)),
            _ => None,
        };
        let sets = |name: Name<'w>| {
            name.uses().into_iter().any(|used| {
                around.holds(used)
                    && !is_handled(used)
                    && matches!(used.parent().kind(), AstKind::AssignmentExpression(it) if it.operator.is_assign())
            })
        };
        leaves || test.is_some_and(|test| test.names().into_iter().any(sets))
    }

    /// Whether work is about something else on each turn of the loop.
    fn varies(&self, work: At<'w>, around: At<'w>) -> bool {
        let (mut open, mut seen) = (vec![work], Vec::<Name<'w>>::new());
        while let Some(code) = open.pop() {
            if code
                .own()
                .any(|at| matches!(at.kind(), AstKind::CallExpression(_)) && TAKING.contains(&at.called()))
            {
                return true;
            }
            for name in code.names() {
                if seen.contains(&name) || !self.step(1) {
                    continue;
                }
                if seen.len() > MAX_NAMES {
                    return true;
                }
                seen.push(name);
                let declared = name.declaration();
                if !around.holds(declared) {
                    let changes = |used: At<'w>| {
                        matches!(used.parent().kind(), AstKind::AssignmentExpression(it) if used.to(&it.left) == used)
                            || matches!(used.parent().kind(), AstKind::UpdateExpression(_))
                            || used
                                .up()
                                .member()
                                .is_some_and(|(_, name)| matches!(name, "push" | "unshift" | "set"))
                    };
                    if name.uses().into_iter().any(|used| around.holds(used) && changes(used)) {
                        return true;
                    }
                    continue;
                }
                if work.holds(declared) || code.holds(declared) {
                    continue;
                }
                if is_head(declared, around) {
                    return true;
                }
                open.extend(name.uses().into_iter().filter_map(filled_with));
                if let AstKind::VariableDeclarator(it) = declared.kind()
                    && let Some(init) = it.init.as_ref().map(|init| declared.to(init))
                    && !self.is_lent(init)
                {
                    if matches!(init.bare().kind(), AstKind::AwaitExpression(_)) {
                        return true;
                    }
                    open.push(init);
                }
            }
        }
        false
    }

    /// A connection that each try takes anew is the same work.
    fn is_lent(&self, init: At<'w>) -> bool {
        let taken = [
            Lib::PgConnection,
            Lib::MysqlConnection,
            Lib::TypeormRunner,
            Lib::PgClient,
            Lib::RedisClient,
        ];
        self.thing(init).is_some_and(|thing| taken.contains(&thing.lib))
    }
}

/// What a use of a list adds to it.
fn filled_with(used: At<'_>) -> Option<At<'_>> {
    let (list, name) = used.up().member()?;
    let call = list.up().parent();
    (matches!(name, "push" | "unshift") && matches!(call.kind(), AstKind::CallExpression(_)))
        .then(|| call.argument(0))
        .flatten()
}

/// A variable that the head of the loop declares.
fn is_head(declared: At, around: At) -> bool {
    let head = match around.kind() {
        AstKind::ForStatement(it) => match &it.init {
            Some(ForStatementInit::VariableDeclaration(init)) => Some(around.to(&**init)),
            _ => None,
        },
        AstKind::ForOfStatement(it) => Some(around.to(&it.left)),
        AstKind::ForInStatement(it) => Some(around.to(&it.left)),
        _ => None,
    };
    head.is_some_and(|head| head.holds(declared))
}
