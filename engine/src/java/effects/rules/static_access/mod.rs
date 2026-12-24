//! `StaticIoAccess` (#5059): a Spring component does database, remote or message I/O through a static method or a
//! statically held instance of this module, so the dependency is in no constructor and nothing can replace it. The
//! I/O has to go through state held in a static field: a static method that is handed the client, or builds one for
//! the call, is left alone.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{ARETURN, GETFIELD, GETSTATIC, INVOKESTATIC};
use crate::java::bytecode::pool::Member;
use crate::java::effects::races::beans;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::kinds::summaries::{Call, Summaries};
use crate::java::effects::kinds::table::{DATABASE, MESSAGE, REMOTE};
use crate::java::effects::report::Report;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "StaticIoAccess";
const KINDS: [&str; 3] = [DATABASE, REMOTE, MESSAGE];
const CHAIN: usize = 8;

struct Access<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
    through: HashMap<(String, bool), bool>,
}

fn top_level(name: &str) -> &str {
    name.split_once('$').map_or(name, |(outer, _)| outer)
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let mut access = Access { program, summaries, through: HashMap::new() };
    for flow in program.all() {
        let def = flow.def();
        let static_context = def.access & ACC_STATIC != 0 && !def.name.contains("lambda$");
        let component = beans::stereotype(&program.index, &flow.owner.class);
        if flow.external || static_context || !component || !flow.analyzed() {
            continue;
        }
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            let Some((kind, path)) = access.io(&flow, index, call) else { continue };
            let Some(holder) = access.holder(&flow, index, call) else { continue };
            let holder = holder.replace(['/', '$'], ".");
            let holder = holder.rsplit('.').next().unwrap_or_default().to_string();
            let detail = format!("{}|{}", flow.name, path.join(">"));
            let extra = vec![("holder", holder.into()), ("kind", kind.into()), ("path", (*path).clone().into())];
            report.add(RULE, &flow, index, detail, extra);
        }
    }
}

impl Access<'_> {
    fn io(&self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>) -> Option<(&'static str, Rc<Vec<String>>)> {
        let site = Call { flow: flow.clone(), index, target: call.clone() };
        let sum = self.summaries.at(self.program, &site);
        KINDS.iter().find_map(|kind| sum.get(kind).map(|path| (*kind, path.clone())))
    }

    /// The other class of this module whose static member gives the call its I/O.
    fn holder(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>) -> Option<Arc<str>> {
        let (holder, through) = if flow.is(index, INVOKESTATIC) {
            (call.owner.clone(), self.through(call, false, 0))
        } else {
            let holder = self.from_static(flow, flow.receiver(index), 0)?;
            let through = self.without_body(call) || self.through(call, true, 0);
            (holder, through)
        };
        let mine = top_level(&holder) == top_level(flow.owner_name())
            || self.program.index.is_subtype(flow.owner_name(), &holder);
        (through && !mine && self.ours(&holder)).then_some(holder)
    }

    /// Whether no body says what the call works on: a library, interface or abstract method.
    fn without_body(&self, call: &Member) -> bool {
        self.program
            .declaration(&call.owner, &call.name, &call.desc)
            .is_none_or(|(declaring, method)| is_abstract(declaring.method(method)))
    }

    fn ours(&self, class: &str) -> bool {
        self.program.index.node(class).is_some() && !self.program.index.is_external(class)
    }

    /// Whether a value comes out of a static field of this module, directly, through an accessor or through calls on
    /// what came out; the class that has the field or the accessor.
    fn from_static(&self, flow: &Rc<MethodFlow>, value: Option<Sources<'_>>, depth: usize) -> Option<Arc<str>> {
        if depth > CHAIN {
            return None;
        }
        Origins::new(flow).identity(value).terminals.items().iter().find_map(|at| {
            let at = *at as usize;
            if flow.is(at, GETSTATIC) {
                return flow.field(at).map(|field| field.owner.clone()).filter(|owner| self.ours(owner));
            }
            let call = flow.call(at)?;
            if !flow.is(at, INVOKESTATIC) {
                return self.from_static(flow, flow.receiver(at), depth + 1);
            }
            (self.ours(&call.owner) && self.gives_static(call)).then(|| call.owner.clone())
        })
    }

    /// Whether a static method returns what a static field of this module holds.
    fn gives_static(&self, call: &Member) -> bool {
        let Some(body) = self.body(call) else { return false };
        let origins = Origins::new(&body);
        (0..body.len()).filter(|at| body.is(*at, ARETURN)).any(|at| {
            origins.identity(body.top(at)).terminals.items().iter().any(|from| body.is(*from as usize, GETSTATIC))
        })
    }

    fn body(&self, call: &Member) -> Option<Rc<MethodFlow>> {
        let (declaring, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
        self.program.body(&declaring, method)
    }

    /// Whether the method does I/O on state held statically: a static field, or, when it runs on a statically held
    /// instance, that instance's own fields.
    fn through(&mut self, call: &Member, held: bool, depth: usize) -> bool {
        let key = (format!("{}.{}{}", call.owner, call.name, call.desc), held);
        if let Some(known) = self.through.get(&key) {
            return *known;
        }
        let Some(body) = self.body(call).filter(|body| body.analyzed() && depth <= CHAIN) else { return false };
        self.through.insert(key.clone(), false);
        let found = (0..body.len()).any(|at| {
            let Some(next) = body.call(at) else { return false };
            if self.io(&body, at, next).is_none() {
                return false;
            }
            if body.is(at, INVOKESTATIC) {
                return self.through(next, false, depth + 1);
            }
            let receiver = body.receiver(at);
            self.from_static(&body, receiver, 0).is_some()
                || held && self.own_field(&body, body.receiver(at))
                || held && self.is_this(&body, body.receiver(at)) && self.through(next, true, depth + 1)
        });
        self.through.insert(key, found);
        found
    }

    fn is_this(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        flow.def().access & ACC_STATIC == 0 && Origins::new(flow).identity(value).parameters.contains(0)
    }

    /// Whether a value comes out of a field of `this`, directly or through calls on what came out.
    fn own_field(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        Origins::new(flow).depends_on(value, |at| {
            flow.is(at, GETFIELD) && flow.operands(at).first().is_some_and(|object| self.is_this(flow, Some(object)))
        })
    }
}
