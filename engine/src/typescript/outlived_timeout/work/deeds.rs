//! What a piece of code changes when it runs, in the order it does so, through the functions of the project.
use super::stops::{is_flag, is_tested};
use super::turns::Order;
use crate::typescript::outlived_timeout::known::acts::{Act, Power};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::{Lib, Thing};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use oxc_syntax::operator::UnaryOperator;
use std::rc::Rc;

/// The most that is remembered of one function. The first ones decide.
const MAX_DEEDS: usize = 24;
const MAX_DEPTH: usize = 300;
/// Calls that keep a function for later instead of running it.
const KEEPERS: [&str; 14] = [
    "setTimeout",
    "setInterval",
    "setImmediate",
    "nextTick",
    "on",
    "once",
    "addEventListener",
    "addListener",
    "subscribe",
    "use",
    "schedule",
    "catch",
    "after",
    "defer",
];

/// What a write is called on an object that nothing is known of.
const STORING: [&str; 12] = [
    "insert",
    "insertInto",
    "insertOne",
    "insertMany",
    "update",
    "updateOne",
    "updateMany",
    "upsert",
    "save",
    "store",
    "persist",
    "put",
];

const PRISMA_LIMITS: [(&str, f64); 2] = [("maxWait", 2_000.0), ("timeout", 5_000.0)];

#[derive(Clone, Copy, Debug)]
pub struct Deed<'w> {
    /// The call in the code that was asked about.
    pub site: At<'w>,
    /// The call that does it, maybe in another file.
    pub call: At<'w>,
    pub act: Act,
    /// The object whose method it is.
    pub lib: Option<Lib>,
    pub is_looped: bool,
    /// Something that comes after it may keep what it gives.
    pub is_kept: bool,
    /// The milliseconds after which the transaction around it is ended by its package. Zero when that is not shown.
    pub ends_after: Option<f64>,
}

#[derive(Default, Debug)]
pub struct Deeds<'w> {
    pub list: Vec<Deed<'w>>,
    /// Some code on the way looks at a flag or a signal of its own.
    pub looks_up: bool,
    /// It looks at a flag of its object before it waits for anything, which stops only what starts later.
    looks_first: bool,
    /// It writes to something that is not known.
    may_keep: bool,
}

impl Deeds<'_> {
    fn keep(&mut self) {
        self.may_keep = true;
        self.list.iter_mut().for_each(|deed| deed.is_kept = true);
    }
}

fn is_call(at: At) -> bool {
    matches!(
        at.kind(),
        AstKind::CallExpression(_) | AstKind::TaggedTemplateExpression(_)
    )
}

/// Whether the code only runs once something else has failed.
fn is_handler(at: At, region: At) -> bool {
    at.ancestors()
        .take_while(|above| *above != region)
        .any(|above| matches!(above.kind(), AstKind::CatchClause(_)))
}

/// `void count();` or `count().catch(log);`: nobody waits for it, with or without a timeout.
fn is_let_go(call: At, region: At) -> bool {
    let mut last = call;
    while last != region {
        let above = last.up();
        match above.kind() {
            AstKind::ExpressionStatement(_) => return true,
            AstKind::UnaryExpression(it) => return it.operator == UnaryOperator::Void,
            AstKind::CallExpression(_) if above.callee() == Some(last) => {}
            _ if above.member().is_some_and(|(object, _)| object == last) => {}
            _ => return false,
        }
        last = above;
    }
    false
}

/// `send({ text: await render() })`: what an argument waits for has ended before the work starts.
fn is_before(at: At, region: At) -> bool {
    is_call(region)
        && at != region
        && at
            .ancestors()
            .take_while(|above| *above != region)
            .any(|above| matches!(above.kind(), AstKind::AwaitExpression(_)) && above.function() == region.function())
}

/// The places where code tests `this.stopped`.
fn own_flags<'w>(region: At<'w>) -> Vec<At<'w>> {
    let is_flag = |at: &At<'w>| {
        at.member().is_some_and(|(object, name)| {
            matches!(object.kind(), AstKind::ThisExpression(_)) && is_flag(name) && is_tested(*at)
        })
    };
    region.own().filter(is_flag).collect()
}

impl<'w> World<'w> {
    /// What a call does, or what runs in a piece of code.
    pub fn deeds(&self, region: At<'w>) -> Rc<Deeds<'w>> {
        self.deeds_with(region, Vec::new(), 0)
    }

    fn deeds_with(&self, region: At<'w>, given: Vec<Option<Thing<'w>>>, depth: usize) -> Rc<Deeds<'w>> {
        let key = (region.key(), given.clone());
        if let Some(known) = self.deeds.borrow().get(&key) {
            return known.clone();
        }
        if depth > MAX_DEPTH || self.is_spent() {
            return Rc::default();
        }
        self.deeds.borrow_mut().insert(key.clone(), Rc::default());
        let before = self.given.borrow().len();
        let bound = region
            .parameters()
            .into_iter()
            .zip(given)
            .filter_map(|(parameter, thing)| Some((parameter, thing?)));
        self.given.borrow_mut().extend(bound);
        let found = Rc::new(self.walked(region, depth));
        self.given.borrow_mut().truncate(before);
        self.deeds.borrow_mut().insert(key, found.clone());
        found
    }

    fn walked(&self, region: At<'w>, depth: usize) -> Deeds<'w> {
        let order = Order::of(region);
        let mut found = {
            let flags: Vec<At<'w>> = own_flags(region);
            let looks_later = flags.iter().any(|flag| order.is_later(*flag));
            let looks_up = looks_later || self.looks_up(region);
            Deeds {
                looks_up,
                looks_first: !flags.is_empty(),
                ..Deeds::default()
            }
        };
        let is_part = |at: &At<'w>| {
            is_call(*at) && !is_handler(*at, region) && !is_let_go(*at, region) && !is_before(*at, region)
        };
        let calls: Vec<At<'w>> = region.own().filter(is_part).collect();
        for call in calls {
            if found.list.len() >= MAX_DEEDS || !self.step(1) {
                break;
            }
            let is_looped = order.is_looped(self, call);
            if let Some(act) = self.act(call) {
                let lib = self.lib_of(call);
                found.list.push(Deed {
                    site: call,
                    call,
                    act,
                    lib,
                    is_looped,
                    is_kept: false,
                    ends_after: None,
                });
                continue;
            }
            if self.may_store(call) {
                found.keep();
            }
            let own_limit = self.transaction_limit(call);
            for inner in self.run_by(call, depth) {
                found.looks_up |= inner.looks_up || inner.looks_first && order.is_later(call);
                found.looks_first |= inner.looks_first;
                if inner.may_keep {
                    found.keep();
                }
                let room = MAX_DEEDS.saturating_sub(found.list.len());
                found.list.extend(inner.list.iter().take(room).map(|deed| Deed {
                    site: call,
                    is_looped: deed.is_looped || is_looped,
                    ends_after: deed.ends_after.or(own_limit),
                    ..*deed
                }));
            }
        }
        found
    }

    /// `await tx.insert(rows)` on an object that nothing is known of.
    fn may_store(&self, call: At<'w>) -> bool {
        STORING.contains(&call.called())
            && call.callee().is_some_and(|callee| callee.member().is_some())
            && matches!(self.callee(call), Callee::Unknown | Callee::Parameter { .. })
    }

    /// How long a Prisma transaction may take: two seconds to start and five to run, unless its options say otherwise.
    fn transaction_limit(&self, call: At<'w>) -> Option<f64> {
        let Callee::Method { thing, names } = self.callee(call) else {
            return None;
        };
        if thing.lib != Lib::Prisma || names != ["$transaction"] {
            return None;
        }
        let options = call.argument(1);
        let Some(shown) = options.and_then(|options| self.object(options)) else {
            return Some(if options.is_some() {
                0.0
            } else {
                PRISMA_LIMITS.iter().map(|(_, usual)| usual).sum()
            });
        };
        let own = PRISMA_LIMITS
            .iter()
            .map(|(name, usual)| match self.property(shown, name) {
                Some(own) => self.number(own),
                None => Some(*usual),
            });
        Some(own.sum::<Option<f64>>().unwrap_or(0.0))
    }

    fn lib_of(&self, call: At<'w>) -> Option<Lib> {
        match self.callee(call) {
            Callee::Method { thing, .. } => Some(thing.lib),
            _ => None,
        }
    }

    /// What the functions do that a call runs before it ends.
    fn run_by(&self, call: At<'w>, depth: usize) -> Vec<Rc<Deeds<'w>>> {
        let callee = self.callee(call);
        let mut found = Vec::new();
        if let Callee::Own(function) = &callee {
            let given = call
                .arguments()
                .into_iter()
                .map(|argument| self.thing(argument))
                .collect();
            found.push(self.deeds_with(*function, given, depth + 1));
        }
        if KEEPERS.contains(&call.called()) {
            return found;
        }
        for argument in call.arguments() {
            if let Value::Code(function) = self.value(argument)
                && function.is_function()
            {
                found.push(self.deeds_with(function, Vec::new(), depth + 1));
            }
        }
        found
    }

    /// Code that reads a signal that neither its caller passes nor it makes.
    fn looks_up(&self, region: At<'w>) -> bool {
        region.own().any(|at| match at.member() {
            Some((object, "aborted" | "throwIfAborted")) => {
                let is_passed = matches!(self.value(object), Value::Parameter { path, .. } if path.is_empty());
                let root = object.member().map_or(object, |(root, _)| root);
                !is_passed && self.thing(root).is_none_or(|thing| thing.lib != Lib::Controller)
            }
            _ => false,
        })
    }
}

impl Deed<'_> {
    /// Whether nobody would want a second one.
    pub fn is_once(&self) -> bool {
        matches!(self.act.power, Power::Once | Power::FreshKey)
    }

    /// Whether it changes something that people rely on.
    pub fn is_write(&self) -> bool {
        self.is_once() || self.act.power == Power::Same
    }
}
