//! What ends work when the time is over, so that it does no harm.
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::wait::{Wait, Work};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use oxc_ast::ast::ObjectPropertyKind;
use regex::Regex;
use std::sync::LazyLock;

const CLOSING: [&str; 14] = [
    "abort",
    "kill",
    "destroy",
    "end",
    "close",
    "cancel",
    "terminate",
    "disconnect",
    "quit",
    "stop",
    "$disconnect",
    "dispose",
    "forceExit",
    "unref",
];

pub fn is_closing(method: &str) -> bool {
    CLOSING.contains(&method)
}

pub fn is_flag(name: &str) -> bool {
    static FLAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)abort|cancel|stop|clos|dispos|destroy|shut|time[d_]*out|expired|done|finish|settled|active|running",
        )
        .expect("pattern")
    });
    FLAG.is_match(name)
}

/// Whether an expression decides something: in the test of an `if`, a loop or a condition.
pub fn is_tested(at: At) -> bool {
    let mut inner = at;
    for above in at.ancestors().take(8) {
        match above.kind() {
            AstKind::IfStatement(it) => return above.to(&it.test) == inner,
            AstKind::WhileStatement(it) => return above.to(&it.test) == inner,
            AstKind::ConditionalExpression(it) => return above.to(&it.test) == inner,
            AstKind::ForStatement(it) => return it.test.as_ref().is_some_and(|test| above.to(test) == inner),
            _ => inner = above,
        }
    }
    false
}

impl<'w> World<'w> {
    /// Whether something shown or likely stops the work: a signal, a flag, a closed connection, or code that waits for
    /// the work after all.
    pub fn is_stopped(&self, wait: &Wait<'w>, work: &Work<'w>, regions: &[At<'w>]) -> bool {
        let closes = regions.iter().chain(&wait.regions).any(|region| self.closes(*region, wait));
        let hands_over = regions.iter().chain(&wait.regions).any(|region| closes_by_helper(self, *region, work, wait));
        closes
            || hands_over
            || self.is_reused(wait, work)
            || self.has_live_signal(wait, work)
            || self.handed_signal(work)
            || self.reads_flag(work)
    }

    fn closes(&self, region: At<'w>, wait: &Wait<'w>) -> bool {
        region.all().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).any(|call| {
            if is_left_out(call, wait) {
                return false;
            }
            if asks_to_stop(call.called()) {
                return true;
            }
            let is_member = call.callee().is_some_and(|callee| callee.member().is_some());
            let is_answer = matches!(call.called(), "end" | "destroy") && call.text().contains("status");
            is_closing(call.called()) && is_member && !is_answer && !self.is_own_controller(call)
        })
    }

    /// A controller ends only the work that reads its signal, which `has_live_signal` looks at.
    fn is_own_controller(&self, call: At<'w>) -> bool {
        let object = call.callee().and_then(At::member).map(|(object, _)| object);
        object.and_then(|object| self.thing(object)).is_some_and(|thing| thing.lib == Lib::Controller)
    }

    /// The variable that keeps the work is used once more.
    fn is_reused(&self, wait: &Wait<'w>, work: &Work<'w>) -> bool {
        work.kept
            .is_some_and(|name| name.uses().into_iter().any(|used| !wait.at.holds(used) && !is_listed(used, wait.at)))
    }

    fn has_live_signal(&self, wait: &Wait<'w>, work: &Work<'w>) -> bool {
        let limit = wait.limit.and_then(|limit| self.number(limit));
        let read = work.body.map(|body| self.outer_names(body)).unwrap_or_default();
        let read = read.into_iter().filter(|name| self.is_signal(*name));
        let mut handed: Vec<At<'w>> = read.collect();
        let calls: Vec<At<'w>> = match work.body {
            Some(body) => body.all().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).collect(),
            None => vec![work.site],
        };
        for call in calls {
            let used = call.arguments().into_iter().enumerate().filter(|(index, _)| self.uses_argument(call, *index));
            handed.extend(used.flat_map(|(_, argument)| self.signals_in(argument)));
        }
        handed.into_iter().any(|signal| self.is_live(signal, limit))
    }

    /// The names that a function reads and does not declare.
    fn outer_names(&self, body: At<'w>) -> Vec<At<'w>> {
        let is_outer = |at: &At<'w>| at.name().is_some_and(|name| !body.holds(name.declaration()));
        body.all().filter(|at| at.is_name()).filter(is_outer).collect()
    }

    /// Whether the called function reads the parameter that takes an argument.
    fn uses_argument(&self, call: At<'w>, index: usize) -> bool {
        let Callee::Own(function) = self.callee(call) else { return true };
        let Some(AstKind::FormalParameter(it)) = function.parameters().get(index).map(|one| one.kind()) else {
            return true;
        };
        let name = it.pattern.get_binding_identifier().and_then(|name| function.to(name).name());
        name.is_none_or(|name: Name<'w>| !name.uses().is_empty())
    }

    /// The signals, and the time limits, that an argument carries.
    pub fn signals_in(&self, argument: At<'w>) -> Vec<At<'w>> {
        if self.is_signal(argument) {
            return vec![argument];
        }
        let Some(object) = self.object(argument) else { return Vec::new() };
        let AstKind::ObjectExpression(it) = object.kind() else { return Vec::new() };
        let mut found = Vec::new();
        for property in &it.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(it) => {
                    let name = it.key.static_name().map(|name| name.display().to_string()).unwrap_or_default();
                    if matches!(name.as_str(), "signal" | "abortSignal" | "cancelToken" | "timeout" | "timeoutMs") {
                        found.push(object.to(&it.value).bare());
                    }
                }
                ObjectPropertyKind::SpreadProperty(it) => {
                    let spread = object.to(&it.argument).bare();
                    if self.object(spread).is_some_and(|inner| inner != object) {
                        found.extend(self.signals_in(spread));
                    }
                }
            }
        }
        found
    }

    /// Whether a signal may come before the wait is over, or with it.
    fn is_live(&self, signal: At<'w>, limit: Option<f64>) -> bool {
        let is_in_time = |own: Option<f64>| match (own, limit) {
            (Some(own), Some(limit)) => own <= limit * 1.1,
            _ => true,
        };
        if let Some(own) = self.number(signal) {
            return is_in_time(Some(own));
        }
        let held = signal.member().filter(|(_, name)| *name == "signal").map_or(signal, |(object, _)| object);
        match self.value(held) {
            Value::Code(made) if made.text().starts_with("AbortSignal.timeout") => {
                is_in_time(made.argument(0).and_then(|own| self.number(own)))
            }
            Value::Code(made) if self.thing(made).is_some_and(|thing| thing.lib == Lib::Controller) => {
                held.name().is_none_or(|name| name.uses().into_iter().any(|used| self.may_abort(used)))
            }
            _ => true,
        }
    }

    /// A use of a controller that aborts it or hands it to code that may.
    fn may_abort(&self, used: At<'w>) -> bool {
        used.up().member().is_none_or(|(_, name)| name == "abort")
    }

    /// Work next to the wait that tests a variable which other code sets.
    fn reads_flag(&self, work: &Work<'w>) -> bool {
        let body = work.body.unwrap_or(work.site);
        self.outer_names(body).into_iter().filter(|at| is_tested(*at)).any(|at| {
            at.name().is_some_and(|name| {
                name.is_mutated()
                    && name.uses().into_iter().any(|used| {
                        !body.holds(used) && matches!(used.parent().kind(), AstKind::AssignmentExpression(_))
                    })
            })
        })
    }
}

/// `runs.requestCancel(id)` or `cancelJob(id)`: the work is told to stop.
fn asks_to_stop(name: &str) -> bool {
    static ASKS: LazyLock<Regex> = LazyLock::new(|| {
        let work =
            "Run|Job|Task|Request|Work|Stream|Session|Process|Execution|Operation|Query|Pipeline|Generation|Turn";
        let pattern = format!(
            "{}|{}(?:{work})",
            "^(?:request|signal|trigger|mark)(?:For|As)?(?:Cancel|Abort|Stop)",
            "^(?:cancel|abort|stop|kill|terminate)(?:Current|Active|All)?"
        );
        Regex::new(&pattern).expect("pattern")
    });
    ASKS.is_match(name)
}

/// `closeQuietly(client)` or `closeAll()`: a function of the project that closes what the work uses.
fn closes_by_helper<'w>(world: &World<'w>, region: At<'w>, work: &Work<'w>, wait: &Wait<'w>) -> bool {
    static CLOSES: LazyLock<Regex> = LazyLock::new(|| {
        let verbs = CLOSING.map(|verb| verb.trim_start_matches('$')).join("|");
        let named = verbs.split('|').map(|verb| format!("{}{}", verb[..1].to_uppercase(), &verb[1..]));
        let inner = named.collect::<Vec<String>>().join("|");
        Regex::new(&format!(r"^(?:{verbs}|discard)(?:[^a-z]|$)|[a-z](?:{inner}|Discard)(?:[^a-z]|$)")).expect("pattern")
    });
    let used = work.body.unwrap_or(work.site).names();
    region.all().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).any(|call| {
        let is_given = |given: At<'w>| given.name().is_some_and(|given| used.contains(&given));
        let is_read = || match world.callee(call) {
            Callee::Own(function) => used.iter().any(|name| function.reads(*name)),
            _ => false,
        };
        CLOSES.is_match(call.called())
            && !is_left_out(call, wait)
            && (call.arguments().into_iter().any(is_given) || is_read())
    })
}

/// `if (connected) client.close()`, where only a success of the wait sets `connected`.
fn is_left_out(call: At, wait: &Wait) -> bool {
    call.ancestors().take_while(|above| !above.is_function()).any(|above| {
        let AstKind::IfStatement(it) = above.kind() else { return false };
        let Some(flag) = above.to(&it.test).name().filter(|_| above.to(&it.consequent).holds(call)) else {
            return false;
        };
        let sets: Vec<At> = flag
            .uses()
            .into_iter()
            .map(At::parent)
            .filter(|set| matches!(set.kind(), AstKind::AssignmentExpression(_)))
            .collect();
        let starts_empty =
            [" = false", " = null", " = undefined"].iter().any(|none| flag.declaration().text().ends_with(none));
        starts_empty && !sets.is_empty() && sets.iter().all(|set| set.span().end > wait.at.span().end)
    })
}

/// `const arms = [work, limit]` and `Promise.race(arms)`: the list is part of the wait.
fn is_listed(used: At, wait: At) -> bool {
    let list = used.up();
    let declared = list.up();
    let AstKind::VariableDeclarator(it) = declared.kind() else { return false };
    let name = it.id.get_binding_identifier().and_then(|name| declared.to(name).name());
    matches!(list.kind(), AstKind::ArrayExpression(_)) && name.is_some_and(|name| wait.reads(name))
}
