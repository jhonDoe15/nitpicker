use super::quiet::{is_parameter, is_quiet_call};
use super::sites::Site;
use crate::typescript::hidden_failure::consumers::{Consumer, Library, Settle};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;

const OWN: &[&str] = &[
    "ack", "nack", "reject", "retry", "ackAll", "retryAll", "commitOffsets", "resolveOffset", "heartbeat", "seek",
    "pause", "resume", "done", "updateProgress", "discard", "moveToFailed", "moveToDelayed", "extendLock",
];
const IDLE: &[&str] = &["setTimeout", "sleep", "delay", "wait", "super"];
const CLEANUPS: &[&str] = &["release", "close", "disconnect", "$disconnect", "end", "destroy", "unlock", "quit"];
const ITERATIONS: &[&str] = &["map", "forEach", "filter", "flatMap", "reduce", "some", "every"];
const READS: &[&str] = &[
    "find", "get", "load", "list", "count", "read", "fetch", "lookup", "search", "select", "exists",
];
const WRITES: &[&str] = &[
    "create", "insert", "update", "upsert", "delete", "remove", "set", "save", "send", "or", "and", "mark", "claim",
    "lock",
];

pub struct Body<'w, 'c> {
    world: &'c World<'w>,
    function: At<'w>,
    consumer: Option<&'c Consumer<'w>>,
    units: Vec<At<'w>>,
}

fn is_checking(called: &str) -> bool {
    words(called)
        .first()
        .is_some_and(|word| matches!(word.as_str(), "parse" | "validate" | "assert" | "safe"))
}

fn is_read(call: At) -> bool {
    let words = words(call.called());
    let posts = call.called() == "fetch" && call.arguments().len() > 1;
    words.first().is_some_and(|word| READS.contains(&word.as_str()))
        && !words.iter().any(|word| WRITES.contains(&word.as_str()))
        && !posts
}

fn is_used_later(call: At) -> bool {
    let mut at = call;
    loop {
        let above = at.up();
        match above.kind() {
            AstKind::AwaitExpression(_) | AstKind::ExpressionStatement(_) | AstKind::ReturnStatement(_) => {
                return true;
            }
            AstKind::ArrowFunctionExpression(_) => return true,
            AstKind::UnaryExpression(it) => return it.operator.is_void(),
            AstKind::ArrayExpression(_) => return above.up().text().starts_with("Promise."),
            AstKind::StaticMemberExpression(it)
                if matches!(it.property.name.as_str(), "then" | "catch" | "finally") =>
            {
                at = above.up();
            }
            AstKind::ConditionalExpression(_) | AstKind::LogicalExpression(_) => at = above,
            _ => return false,
        }
    }
}

fn exits(at: At) -> bool {
    match at.kind() {
        AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_) => true,
        AstKind::BlockStatement(block) => block.body.last().is_some_and(|last| exits(at.to(last))),
        _ => false,
    }
}

fn apart(unit: At, region: At) -> bool {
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

impl<'w, 'c> Body<'w, 'c> {
    pub fn of(world: &'c World<'w>, function: At<'w>, consumer: Option<&'c Consumer<'w>>) -> Body<'w, 'c> {
        let mut body = Body {
            world,
            function,
            consumer,
            units: Vec::new(),
        };
        body.units = function.all().filter(|at| body.is_unit(*at)).collect();
        body
    }

    fn is_unit(&self, at: At<'w>) -> bool {
        match at.kind() {
            AstKind::AwaitExpression(it) => {
                let awaited = at.to(&it.argument).bare();
                !matches!(awaited.kind(), AstKind::CallExpression(_) | AstKind::NewExpression(_))
            }
            AstKind::CallExpression(_) => is_used_later(at) && !self.is_exempt(at),
            _ => false,
        }
    }

    fn is_exempt(&self, call: At<'w>) -> bool {
        let called = call.called();
        let member = call.callee().and_then(At::member);
        let chains = member.is_some() && matches!(called, "then" | "catch" | "finally");
        let iterates = ITERATIONS.contains(&called) && call.arguments().iter().any(|given| given.is_function());
        let of_message = member.is_some_and(|(object, _)| is_parameter(object) && self.function.holds(object));
        let cleans = CLEANUPS.contains(&called)
            && call.ancestors().any(|above| {
                matches!(above.up().kind(), AstKind::TryStatement(it) if it.finalizer.as_ref()
                    .is_some_and(|last| above.up().to(&**last) == above))
            });
        chains
            || iterates
            || cleans
            || of_message && !matches!(self.consumer.map(|it| it.library), None)
            || call.text().starts_with("Promise.")
            || OWN.contains(&called)
            || IDLE.contains(&called)
            || is_checking(called)
            || is_quiet_call(self.world, call, 0)
    }

    pub fn units(&self) -> &[At<'w>] {
        &self.units
    }

    pub fn calls(&self) -> Vec<At<'w>> {
        self.function
            .all()
            .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)) && is_used_later_or_kept(*at))
            .collect()
    }

    pub fn work_in(&self, region: At<'w>) -> Vec<At<'w>> {
        self.units.iter().copied().filter(|unit| region.holds(*unit)).collect()
    }

    pub fn stands_alone(&self, region: At<'w>) -> bool {
        let outside = |unit: &At<'w>| {
            !region.holds(*unit) && !unit.holds(region) && !is_read(*unit) && !apart(*unit, region)
        };
        !self.units.iter().any(outside)
            && self.units.iter().any(|unit| region.holds(*unit))
            && !self.is_one_of_many(region)
            && !self.throws_after(region)
    }

    fn is_batch(&self, iterated: At<'w>) -> bool {
        let Some(consumer) = self.consumer else { return false };
        let in_handler = |at: At<'w>| {
            at.name()
                .is_some_and(|name| consumer.handler.holds(name.declaration()) && is_parameter(at))
        };
        let destructured = |at: At<'w>| {
            at.name().is_some_and(|name| {
                name.declaration()
                    .ancestors()
                    .take(3)
                    .any(|above| matches!(above.kind(), AstKind::FormalParameter(_)))
            })
        };
        match iterated.member() {
            Some((object, name)) => {
                matches!(name, "Records" | "messages") && (in_handler(object) || destructured(object))
            }
            None => {
                matches!(consumer.library, Library::PgBoss | Library::PgBossBatch | Library::SqsConsumer)
                    && in_handler(iterated)
            }
        }
    }

    fn is_one_of_many(&self, region: At<'w>) -> bool {
        region
            .ancestors()
            .take_while(|above| *above != self.function)
            .any(|above| match above.kind() {
                AstKind::ForOfStatement(it) => !self.is_batch(above.to(&it.right).bare()),
                AstKind::ForInStatement(_)
                | AstKind::ForStatement(_)
                | AstKind::WhileStatement(_)
                | AstKind::DoWhileStatement(_) => true,
                AstKind::ArrowFunctionExpression(_) | AstKind::Function(_) => {
                    let call = above.up();
                    let Some(callee) = call.callee() else { return false };
                    match callee.member() {
                        Some((object, name)) => ITERATIONS.contains(&name) && !self.is_batch(object),
                        None => {
                            matches!(callee.text(), "pMap" | "mapLimit")
                                && call.argument(0).is_none_or(|first| !self.is_batch(first))
                        }
                    }
                }
                _ => false,
            })
    }

    fn throws_after(&self, region: At<'w>) -> bool {
        let handles_outer = |at: At<'w>| {
            at.ancestors().any(|above| {
                matches!(above.kind(), AstKind::CatchClause(_))
                    && above.parent().holds(region)
            })
        };
        self.function.own().any(|at| {
            matches!(at.kind(), AstKind::ThrowStatement(_))
                && at.span().start >= region.span().end
                && !handles_outer(at)
        })
    }

    pub fn settles(&self, site: &Site<'w>) -> bool {
        let Some(consumer) = self.consumer else { return true };
        if consumer.settle == Settle::Return {
            return true;
        }
        let first = consumer.handler.parameters().first().and_then(|first| first.bound());
        let is_settle = |at: &At<'w>| match (consumer.settle, at.kind()) {
            (Settle::Call(name), AstKind::CallExpression(_)) => at.called() == name,
            (Settle::Done, AstKind::CallExpression(_)) => {
                at.called() == "done" && at.arguments().first().is_none_or(|given| given.text() == "null")
            }
            (Settle::GivenBack, AstKind::ReturnStatement(it)) => it
                .argument
                .as_ref()
                .is_some_and(|value| at.to(value).bare().name().is_some_and(|name| Some(name) == first)),
            _ => false,
        };
        let settles: Vec<At<'w>> = self.function.all().filter(is_settle).collect();
        let is_early = |at: &At<'w>| at.span().end <= site.region.span().start && !apart(*at, site.region);
        if consumer.settle != Settle::GivenBack && settles.iter().any(is_early) {
            return false;
        }
        let leaves = site.handler.is_some_and(|handler| {
            handler.own().any(|at| {
                matches!(
                    at.kind(),
                    AstKind::ReturnStatement(_) | AstKind::BreakStatement(_) | AstKind::ContinueStatement(_)
                )
            })
        });
        let finalizer = match site.region.kind() {
            AstKind::TryStatement(it) => it.finalizer.as_ref().map(|last| site.region.to(&**last)),
            _ => None,
        };
        settles.into_iter().any(|at| {
            site.handler.is_some_and(|handler| handler.holds(at))
                || finalizer.is_some_and(|last| last.holds(at))
                || !leaves && at.span().start >= site.region.span().end && !apart(at, site.region)
        })
    }
}

fn is_used_later_or_kept(call: At) -> bool {
    is_used_later(call) || matches!(call.up().kind(), AstKind::VariableDeclarator(_))
}
