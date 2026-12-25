use super::super::values::Value;
use super::scopes::locks;
use super::{Context, Frame, Function, Site, Walk};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::{ACC_ABSTRACT, ACC_SYNCHRONIZED};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::stale::value::{slot, target};
use rustc_hash::FxHashMap;
use std::rc::Rc;
use std::sync::Arc;

const DEEPEST: usize = 14;
const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const REWRITES: &[&str] = &[
    "copyProperties",
    "map",
    "updateValue",
    "populate",
    "merge",
    "copyNonNullProperties",
];

impl Walk<'_> {
    pub(in super::super) fn call(
        &mut self,
        at: Site,
        member: &Arc<Member>,
        arguments: Vec<Value>,
        opcode: u8,
    ) -> Value {
        let fixed = opcode == INVOKESTATIC;
        self.now = at;
        if let (false, Some(function @ Value::Function(_))) = (fixed, arguments.first())
            && self.abstract_call(member)
        {
            let function = function.clone();
            return self.apply(at, &function, &arguments[1..]);
        }
        if self.takes_a_lock(member, &arguments, fixed) {
            self.locked = true;
        }
        if locks::manual_transaction(member) {
            self.context.hidden = true;
        }
        if let Some(body) = self.body(member, &arguments, opcode) {
            return self.inside(at, &body, &arguments);
        }
        if &*member.name == "<init>" {
            self.built(member, &arguments);
            self.defined(member, &arguments);
            return Value::Unknown;
        }
        if let Some(value) = self.data_call(at, member, &arguments, fixed) {
            return value;
        }
        if let Some(value) = self.template(at, member, &arguments) {
            return value;
        }
        if let Some(value) = self.library_call(at, member, &arguments, fixed) {
            return value;
        }
        self.unknown_call(at, member, &arguments, fixed)
    }

    fn unknown_call(&mut self, at: Site, member: &Member, arguments: &[Value], fixed: bool) -> Value {
        if REWRITES.contains(&&*member.name) {
            arguments
                .iter()
                .skip(usize::from(!fixed))
                .for_each(|argument| self.rewrite(argument));
        }
        let hidden = Context {
            hidden: true,
            ..self.context.clone()
        };
        let before = std::mem::replace(&mut self.context, hidden);
        for argument in arguments.iter().skip(usize::from(!fixed)) {
            if self.runs(argument) {
                self.apply(at, argument, &[]);
            }
        }
        self.context = before;
        if descriptor::returns(&member.desc) == "V" {
            Value::Unknown
        } else {
            self.make(None)
        }
    }

    fn runs(&self, value: &Value) -> bool {
        let anonymous = |class: Arc<str>| self.program().anonymous(&class);
        self.function(value).is_some() || self.class_made(value).is_some_and(anonymous)
    }

    fn abstract_call(&self, member: &Member) -> bool {
        let class = self.program().index.library(&member.owner);
        let method = class.as_ref().and_then(|class| {
            class
                .class()?
                .methods
                .iter()
                .find(|method| method.name == member.name && method.desc == member.desc)
        });
        method.is_none_or(|method| method.access & ACC_ABSTRACT != 0)
    }

    fn target(&self, member: &Arc<Member>) -> Option<Rc<MethodFlow>> {
        let key = Arc::as_ptr(member);
        if let Some((_, known)) = self.world.targets.borrow().get(&key) {
            return known.clone();
        }
        let found = target(self.program(), member);
        self.world
            .targets
            .borrow_mut()
            .insert(key, (member.clone(), found.clone()));
        found
    }

    fn body(&self, member: &Arc<Member>, arguments: &[Value], opcode: u8) -> Option<Rc<MethodFlow>> {
        let program = self.program();
        let declared = |class: &str| {
            let (owner, method) = program.declaration(class, &member.name, &member.desc)?;
            let abstracted = owner.method(method).access & ACC_ABSTRACT != 0;
            program
                .body(&owner, method)
                .filter(|flow| !abstracted && flow.analyzed())
        };
        if opcode == INVOKESTATIC || opcode == INVOKESPECIAL {
            return declared(&member.owner);
        }
        let made = arguments.first().and_then(|this| self.class_made(this));
        made.and_then(|class| declared(&class)).or_else(|| self.target(member))
    }

    pub(super) fn inside(&mut self, at: Site, body: &Rc<MethodFlow>, arguments: &[Value]) -> Value {
        let fixed = body.def().access & ACC_STATIC != 0;
        let this = if fixed {
            Value::Unknown
        } else {
            arguments.first().cloned().unwrap_or(Value::Unknown)
        };
        let slots = arguments
            .iter()
            .enumerate()
            .map(|(position, value)| (slot(body, position), value.clone()));
        let caller = &self.frames[at.frame].this;
        let own = this == *caller && this != Value::Unknown || self.class_made(&this).is_some();
        self.enter(
            body,
            slots.collect(),
            this,
            Some(at),
            !fixed && (!own || self.world.woven),
        )
    }

    pub(super) fn enter(
        &mut self,
        flow: &Rc<MethodFlow>,
        slots: FxHashMap<u32, Value>,
        this: Value,
        caller: Option<Site>,
        proxied: bool,
    ) -> Value {
        if self.active.len() > DEEPEST || self.active.contains(&flow.id) || !flow.analyzed() {
            return Value::Unknown;
        }
        let before = self.context.clone();
        let frame = self.frames.len();
        let (values, returned) = (Vec::new(), Vec::new());
        self.frames.push(Frame {
            flow: flow.clone(),
            caller,
            this,
            slots,
            values,
            returned,
        });
        let opened = self.transactional(flow, proxied);
        let lock = flow.def().access & ACC_SYNCHRONIZED != 0
            || self.world.guards.everywhere && proxied
            || self.world.guards.hold(flow.def().annotations())
            || self.world.guards.hold(flow.owner.class.annotations());
        self.held += usize::from(lock);
        let apart = proxied && caller.is_some() && flow.def().annotation(ASYNC).is_some();
        if apart {
            self.context = Context::default();
        }
        self.active.push(flow.id);
        self.walk(frame);
        self.active.pop();
        if let Some(opened) = opened {
            self.close(opened);
        }
        self.held -= usize::from(lock);
        self.context = Context {
            hidden: self.context.hidden && !apart && opened.is_none(),
            ..before.clone()
        };
        self.context.hidden |= before.hidden;
        let done = &mut self.frames[frame];
        done.values = Vec::new();
        done.slots = FxHashMap::default();
        let value = Value::any(std::mem::take(&mut done.returned));
        if apart { self.make(None) } else { value }
    }

    pub(in super::super) fn apply(&mut self, at: Site, function: &Value, arguments: &[Value]) -> Value {
        let Some(known) = self.function(function).cloned() else {
            return self.apply_object(at, function, arguments);
        };
        match known {
            Function::Body { flow, captured } => {
                let taken =
                    descriptor::argument_count(&flow.def().desc) + usize::from(flow.def().access & ACC_STATIC == 0);
                let mut all = captured;
                all.extend(arguments.iter().cloned());
                all.resize(taken, Value::Unknown);
                let this = if flow.def().access & ACC_STATIC == 0 {
                    all[0].clone()
                } else {
                    Value::Unknown
                };
                let slots = all
                    .iter()
                    .enumerate()
                    .map(|(at, value)| (slot(&flow, at), value.clone()))
                    .collect();
                self.enter(&flow, slots, this, Some(at), false)
            }
            Function::Reference { member, captured } => {
                let mut all = captured;
                all.extend(arguments.iter().cloned());
                if &*member.name == "<init>" {
                    let made = self.make(Some(&member.owner));
                    all.insert(0, made.clone());
                    self.call(at, &member, all, INVOKESPECIAL);
                    return made;
                }
                let takes = descriptor::argument_count(&member.desc);
                let found = self.program().declaration(&member.owner, &member.name, &member.desc);
                let fixed = found.map_or(all.len() == takes, |(owner, method)| {
                    owner.method(method).access & ACC_STATIC != 0
                });
                all.resize(takes + usize::from(!fixed), Value::Unknown);
                let opcode = if fixed { INVOKESTATIC } else { INVOKESPECIAL - 1 };
                self.call(at, &member, all, opcode)
            }
        }
    }

    fn apply_object(&mut self, at: Site, object: &Value, arguments: &[Value]) -> Value {
        let class = self
            .class_made(object)
            .and_then(|class| self.program().index.node(&class));
        let Some(class) = class else { return Value::Unknown };
        let bodies = self.program().bodies(class);
        let [body] = &bodies[..] else { return Value::Unknown };
        let mut all = vec![object.clone()];
        all.extend(arguments.iter().cloned());
        all.resize(descriptor::argument_count(&body.def().desc) + 1, Value::Unknown);
        self.inside(at, body, &all)
    }
}
