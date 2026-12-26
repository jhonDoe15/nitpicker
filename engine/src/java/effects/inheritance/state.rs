//! What running a method does to the private fields of one class, following the calls it makes on `this`.
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::opcodes::{
    AASTORE, GETFIELD, IFNONNULL, IFNULL, INVOKESPECIAL, INVOKESTATIC, POP, POP2, PUTFIELD, PUTSTATIC,
};
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::index::{ACC_FINAL, ACC_PRIVATE};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{Program, is_abstract};
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

pub type Fields = BTreeSet<Arc<str>>;

/// How far up a superclass chain a lookup goes, which also ends a cycle in broken class files.
pub const DEPTH: usize = 40;

/// A method's name and descriptor.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key(Arc<str>, Arc<str>);

impl Key {
    pub fn of(method: &Method) -> Key {
        Key(method.name.clone(), method.desc.clone())
    }
}

/// Calls that change the object they are made on, when it is a JDK or Guava container, counter or builder.
const CHANGES: &[&str] = &[
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "put",
    "putAll",
    "putIfAbsent",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "remove",
    "removeAll",
    "removeIf",
    "retainAll",
    "clear",
    "push",
    "pop",
    "offer",
    "poll",
    "set",
    "incrementAndGet",
    "getAndIncrement",
    "decrementAndGet",
    "getAndDecrement",
    "addAndGet",
    "getAndAdd",
    "increment",
    "compareAndSet",
    "getAndSet",
    "append",
    "insert",
    "delete",
    "countDown",
];
const CONTAINERS: &[&str] = &["java/util/", "java/lang/StringBuilder", "com/google/common/collect/"];

#[derive(Default)]
pub struct Seen {
    pub methods: HashSet<(Arc<str>, Key)>,
    /// Fields of the class that are assigned or changed in place.
    pub written: Fields,
    /// Fields that are assigned, which a method that fills its own cache does before answering.
    pub written_directly: Fields,
    /// Fields whose value is used for something other than changing it.
    pub read: Fields,
    /// Fields that are compared with `null`, by a method that therefore copes with them never being set.
    pub null_checked: Fields,
    /// `this` was handed to code this walk does not follow.
    pub escapes: bool,
}

pub struct Walk<'p> {
    program: &'p Program,
    /// The class that declares the fields.
    owner: Arc<str>,
    /// The class of `this` for calls that dispatch: `None` follows only calls that cannot be overridden.
    receiver: Option<Arc<Loaded>>,
}

pub fn is_this(flow: &MethodFlow, value: Sources<'_>) -> bool {
    let found = Origins::new(flow).identity(Some(value));
    let own = found.terminals.is_empty() && found.parameters.items() == [0];
    flow.def().access & ACC_STATIC == 0 && !value.is_empty() && own
}

impl<'p> Walk<'p> {
    pub fn private(program: &'p Program, owner: &Arc<Loaded>) -> Walk<'p> {
        Walk {
            program,
            owner: owner.class.name.clone(),
            receiver: None,
        }
    }

    pub fn whole(program: &'p Program, class: &Arc<Loaded>) -> Walk<'p> {
        Walk {
            program,
            owner: class.class.name.clone(),
            receiver: Some(class.clone()),
        }
    }

    pub fn owned_by(mut self, owner: &Arc<Loaded>) -> Walk<'p> {
        self.owner = owner.class.name.clone();
        self
    }

    pub fn from(&self, start: Rc<MethodFlow>) -> Seen {
        let mut seen = Seen::default();
        let mut queue = VecDeque::from([start]);
        let mut visited = HashSet::new();
        while let Some(flow) = queue.pop_front() {
            if !visited.insert(flow.id) || visited.len() > 200 {
                continue;
            }
            if !flow.analyzed() {
                seen.escapes = true;
                continue;
            }
            self.method(&flow, &mut seen, &mut queue);
        }
        seen.escapes |= visited.len() > 200;
        seen
    }

    fn method(&self, flow: &MethodFlow, seen: &mut Seen, queue: &mut VecDeque<Rc<MethodFlow>>) {
        let mut changed_only = HashSet::new();
        let mut loads = Vec::new();
        for at in (0..flow.len()).filter(|at| flow.reached(*at)) {
            self.field_use(flow, at, seen, &mut loads);
            let stored = [PUTFIELD, PUTSTATIC, AASTORE].iter().any(|opcode| flow.is(at, *opcode));
            if stored && flow.operands(at).last().is_some_and(|value| is_this(flow, value)) {
                seen.escapes = true;
            }
            if flow.call(at).is_some() {
                self.call(flow, at, seen, queue, &mut changed_only);
            }
            let arguments = flow.dynamic(at).map_or(&[][..], |call| &call.arguments);
            for argument in arguments {
                if let Const::Handle(handle) = argument {
                    queue.extend(self.follow(&handle.member, handle.tag == 7, seen));
                }
            }
        }
        for at in (0..flow.len()).filter(|at| tests_null(flow, *at)) {
            let compared = flow
                .operands(at)
                .first()
                .map(|value| Origins::new(flow).identity(Some(value)).terminals);
            let fields = loads
                .iter()
                .filter(|(load, _)| compared.as_ref().is_some_and(|found| found.contains(*load)));
            seen.null_checked.extend(fields.map(|(_, name)| name.clone()));
        }
        let read = loads.into_iter().filter(|(at, _)| !changed_only.contains(at));
        seen.read.extend(read.map(|(_, name)| name));
    }

    /// A read or write of a field of the object itself.
    fn field_use(&self, flow: &MethodFlow, at: usize, seen: &mut Seen, loads: &mut Vec<(u32, Arc<str>)>) {
        let Some(field) = flow.field(at).filter(|field| self.declares(&field.owner, &field.name)) else {
            return;
        };
        if !flow.operands(at).first().is_some_and(|target| is_this(flow, target)) {
            return;
        }
        if flow.is(at, PUTFIELD) {
            seen.written.insert(field.name.clone());
            seen.written_directly.insert(field.name.clone());
        } else if flow.is(at, GETFIELD) {
            loads.push((at as u32, field.name.clone()));
        }
    }

    fn declares(&self, owner: &str, name: &str) -> bool {
        let Some(node) = self.program.index.node(&self.owner) else {
            return false;
        };
        let private = |field: &crate::java::bytecode::class::Field| {
            &*field.name == name && field.access & ACC_PRIVATE != 0 && field.access & ACC_STATIC == 0
        };
        *owner == *self.owner && node.class.fields.iter().any(private)
    }

    fn call(
        &self,
        flow: &MethodFlow,
        at: usize,
        seen: &mut Seen,
        queue: &mut VecDeque<Rc<MethodFlow>>,
        changed_only: &mut HashSet<u32>,
    ) {
        let Some(call) = flow.call(at) else { return };
        let operands = flow.operands(at);
        let statically = flow.is(at, INVOKESTATIC);
        let passed = operands.iter().skip(usize::from(!statically));
        if passed.clone().any(|value| is_this(flow, value)) {
            seen.escapes = true;
        }
        let Some(receiver) = operands.first().filter(|_| !statically) else {
            return;
        };
        if is_this(flow, receiver) {
            queue.extend(self.follow(call, flow.is(at, INVOKESPECIAL), seen));
            return;
        }
        let contained = CONTAINERS.iter().any(|prefix| call.owner.starts_with(prefix));
        if !contained || !CHANGES.contains(&&*call.name) {
            return;
        }
        let terminals = Origins::new(flow).identity(Some(receiver)).terminals;
        for load in terminals.items() {
            let index = *load as usize;
            let field = flow
                .field(index)
                .filter(|field| self.declares(&field.owner, &field.name));
            let Some(field) = field.filter(|_| flow.is(index, GETFIELD)) else {
                continue;
            };
            seen.written.insert(field.name.clone());
            let ignored = call.desc.ends_with(")V") || flow.is(at + 1, POP) || flow.is(at + 1, POP2);
            if ignored {
                changed_only.insert(*load);
            }
        }
    }

    /// The body a call runs: the nearest superclass that declares it, before any interface.
    fn resolve(&self, from: &str, name: &str, desc: &str) -> Option<(Arc<Loaded>, usize)> {
        let mut kind: Arc<str> = Arc::from(from);
        for _ in 0..DEPTH {
            if let Some(found) = self.program.index.declared(&kind, name, desc) {
                return Some(found);
            }
            let Some(next) = self
                .program
                .index
                .node(&kind)
                .and_then(|node| node.class.super_name.clone())
            else {
                break;
            };
            kind = next;
        }
        self.program.declaration(from, name, desc)
    }

    /// A call on `this`: `exact` names the body to run, otherwise the receiver's class picks it.
    /// The body of a method the object calls on itself; `exact` when no override can run instead.
    fn follow(&self, called: &Member, exact: bool, seen: &mut Seen) -> Option<Rc<MethodFlow>> {
        let index = &self.program.index;
        let from = match &self.receiver {
            Some(class) if !exact => class.class.name.clone(),
            _ => Arc::from(&*called.owner),
        };
        let (declaring, method) = self.resolve(&from, &called.name, &called.desc)?;
        let def = &declaring.class.methods[method];
        let closed = def.access & (ACC_PRIVATE | ACC_FINAL) != 0 || declaring.class.access & ACC_FINAL != 0;
        if self.receiver.is_none() && (!closed || declaring.class.name != self.owner) {
            return None;
        }
        seen.methods
            .insert((declaring.class.name.clone(), Key(def.name.clone(), def.desc.clone())));
        let has_body = !is_abstract(def) && index.node(&declaring.class.name).is_some();
        has_body.then(|| self.program.flow(&declaring, method))
    }
}

/// Whether an instruction asks whether a value is null.
fn tests_null(flow: &MethodFlow, at: usize) -> bool {
    flow.is(at, IFNULL)
        || flow.is(at, IFNONNULL)
        || flow
            .call(at)
            .is_some_and(|call| &*call.owner == "java/util/Objects" && matches!(&*call.name, "isNull" | "nonNull"))
}
