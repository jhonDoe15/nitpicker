//! `StaticIoAccess` (#5059): a Spring component does database, remote or message I/O through a static method or a
//! statically held instance of a class of the build, so the dependency is in no constructor and nothing can
//! replace it. The I/O has to go through state held in a static field: a static method that is handed the client, or
//! builds one for the call, is left alone, and so is a call that is handed a client, a `ThreadLocal`, or a static
//! field a non-private method sets from its parameter, itself or through private methods of the class.
mod setters;
mod values;

use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{DATABASE, MESSAGE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::races::beans;
use crate::java::effects::report::Report;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "StaticIoAccess";
const KINDS: [&str; 3] = [DATABASE, REMOTE, MESSAGE];
const CHAIN: usize = 8;

struct Access<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
    through: HashMap<(String, bool), bool>,
    open: HashSet<(String, bool)>,
    cut: bool,
}

fn top_level(name: &str) -> &str {
    name.split_once('$').map_or(name, |(outer, _)| outer)
}

/// Whether the method is static, or is the body of a lambda written in static methods only.
fn static_context(flow: &MethodFlow) -> bool {
    let name = &*flow.def().name;
    let written_in = match name.strip_prefix("lambda$") {
        Some(rest) => rest.split('$').next(),
        None => name.split_once("$lambda").map(|(outer, _)| outer),
    };
    let Some(outer) = written_in else {
        return flow.def().access & ACC_STATIC != 0;
    };
    match outer {
        "static" => true,
        "new" => false,
        _ => {
            let mut same = flow
                .owner
                .class
                .methods
                .iter()
                .filter(|method| *method.name == *outer)
                .peekable();
            same.peek().is_some() && same.all(|method| method.access & ACC_STATIC != 0)
        }
    }
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let mut access = Access {
        program,
        summaries,
        through: HashMap::new(),
        open: HashSet::new(),
        cut: false,
    };
    for flow in program.all().iter() {
        let component = beans::stereotype(&program.index, &flow.owner.class);
        if flow.external || !component || !flow.analyzed() || static_context(flow) {
            continue;
        }
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            let Some((kind, path)) = access.io(flow, index, call) else {
                continue;
            };
            let Some(holder) = access.holder(flow, index, call) else {
                continue;
            };
            let holder = holder.replace(['/', '$'], ".");
            let holder = holder.rsplit('.').next().unwrap_or_default().to_string();
            let detail = format!("{}|{}", flow.name(), path.join(">"));
            let extra = vec![
                ("holder", holder.into()),
                ("kind", kind.into()),
                ("path", (*path).clone().into()),
            ];
            report.add(RULE, flow, index, detail, extra);
        }
    }
}

impl Access<'_> {
    fn io(&self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>) -> Option<(&'static str, Rc<Vec<String>>)> {
        let site = Call {
            flow: flow.clone(),
            index,
            target: call.clone(),
        };
        let sum = self.summaries.at(self.program, &site);
        KINDS
            .iter()
            .find_map(|kind| sum.get(kind).map(|path| (*kind, path.clone())))
    }

    /// The other class of the build whose static member gives the call its I/O.
    fn holder(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>) -> Option<Arc<str>> {
        if self.handed(flow, index) {
            return None;
        }
        let (holder, through) = if flow.is(index, INVOKESTATIC) {
            (call.owner.clone(), self.through(call, false, 0))
        } else {
            let holder = self.from_static(flow, flow.receiver(index))?;
            (holder, self.without_body(call) || self.through(call, true, 0))
        };
        let mine = top_level(&holder) == top_level(flow.owner_name())
            || self.program.index.is_subtype(flow.owner_name(), &holder);
        (through && !mine && self.ours(&holder)).then_some(holder)
    }

    fn ours(&self, class: &str) -> bool {
        self.program.index.node(class).is_some()
    }

    fn body(&self, call: &Member) -> Option<Rc<MethodFlow>> {
        let (declaring, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
        self.program.body(&declaring, method)
    }

    /// Whether no body says what the call works on: a library, interface or abstract method.
    fn without_body(&self, call: &Member) -> bool {
        self.program
            .declaration(&call.owner, &call.name, &call.desc)
            .is_none_or(|(declaring, method)| is_abstract(declaring.method(method)))
    }

    /// Whether the method does I/O on state held statically: a static field, or, when it runs on a statically held
    /// instance, that instance's own fields. A `false` that rests on a method still being looked at, or on the depth
    /// limit, is not kept.
    fn through(&mut self, call: &Member, held: bool, depth: usize) -> bool {
        let key = (format!("{}.{}{}", call.owner, call.name, call.desc), held);
        if let Some(known) = self.through.get(&key) {
            return *known;
        }
        if depth > CHAIN || self.open.contains(&key) {
            self.cut = true;
            return false;
        }
        let Some(body) = self.body(call).filter(|body| body.analyzed()) else {
            return false;
        };
        let before = std::mem::replace(&mut self.cut, false);
        self.open.insert(key.clone());
        let found = (0..body.len()).any(|at| self.site(&body, at, held, depth));
        self.open.remove(&key);
        if found || !self.cut {
            self.through.insert(key, found);
        }
        self.cut |= before;
        found
    }

    fn site(&mut self, body: &Rc<MethodFlow>, at: usize, held: bool, depth: usize) -> bool {
        let Some(next) = body.call(at) else { return false };
        if self.io(body, at, next).is_none() || self.handed(body, at) {
            return false;
        }
        if body.is(at, INVOKESTATIC) {
            return self.through(next, false, depth + 1);
        }
        if self.from_static(body, body.receiver(at)).is_some() {
            return self.without_body(next) || self.through(next, true, depth + 1);
        }
        held && (self.own_field(body, body.receiver(at))
            || Self::is_this(body, body.receiver(at)) && self.through(next, true, depth + 1))
    }
}
