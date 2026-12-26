//! `scopes/Locks.java`: lock scopes (a `synchronized` method or block, a `Lock` or `Mutex` from `lock` to the last
//! `unlock` of the same object, a semaphore with one permit) and connections without auto-commit; and whether a
//! call under a lock only runs while a field the lock fills is still empty.
use super::permits::Permits;
use super::{Scope, simple};
use crate::java::bytecode::code::opcodes::{
    ATHROW, GETFIELD, GETSTATIC, GOTO, ICONST_0, IRETURN, MONITORENTER, MONITOREXIT, PUTFIELD, PUTSTATIC, RETURN,
};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_SYNCHRONIZED;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::Call;
use std::collections::HashSet;
use std::rc::Rc;

const PAIRS: &[(&str, &[&str], &[&str])] = &[
    (
        "java/util/concurrent/locks/Lock",
        &["lock", "lockInterruptibly", "tryLock"],
        &["unlock"],
    ),
    ("kotlinx/coroutines/sync/Mutex", &["lock", "tryLock"], &["unlock"]),
];
const SEMAPHORES: &[&str] = &["java/util/concurrent/Semaphore", "kotlinx/coroutines/sync/Semaphore"];
const ACQUIRE: &[&str] = &["acquire", "acquireUninterruptibly", "tryAcquire"];
const MUTATORS: &[&str] = &[
    "put",
    "putIfAbsent",
    "putAll",
    "set",
    "add",
    "addAll",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "offer",
    "replace",
    "store",
    "lazySet",
    "setValue",
    "setPlain",
    "setRelease",
    "getAndSet",
    "compareAndSet",
    "remove",
    "clear",
];
const FILLS: &[&str] = &["computeIfAbsent", "compute", "merge", "computeIfPresent"];

pub(super) struct Locks<'a> {
    program: &'a Program,
    permits: Permits<'a>,
}

fn returns(opcode: i32) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&opcode)
}

/// `Locks.object`: the locals and fields the receiver (or first operand) of a node comes from.
fn object(flow: &MethodFlow, index: usize) -> HashSet<String> {
    let value = if flow.call(index).is_some() {
        flow.receiver(index)
    } else {
        flow.operands(index).first().copied()
    };
    let mut keys = HashSet::new();
    let Some(value) = value else { return keys };
    let identity = Origins::new(flow).identity(Some(value));
    keys.extend(identity.slots.items().iter().map(|slot| format!("slot:{slot}")));
    for terminal in identity.terminals.items() {
        if let Some(field) = flow.field(*terminal as usize) {
            keys.insert(format!("field:{}.{}", field.owner, field.name));
        }
    }
    keys
}

/// `Locks.guards`: whether the branch at `jump` skips `site` or leaves before it.
fn guards(flow: &MethodFlow, jump: usize, target: usize, site: usize) -> bool {
    if target > site {
        return true;
    }
    let leaves = |index: usize| {
        let opcode = flow.opcode(index);
        let away = flow.is(index, GOTO) && flow.jump(index).is_some_and(|label| label > site);
        returns(opcode) || opcode == i32::from(ATHROW) || away
    };
    (jump + 1..target).any(leaves)
}

/// `Locks.accessor`: the property an own getter or setter (`getName`, `setName`) of the class reads or writes.
fn accessor(flow: &MethodFlow, call: &Member, prefix: &str) -> Option<String> {
    if *call.owner != *flow.owner_name() {
        return None;
    }
    let property = call.name.strip_prefix(prefix)?;
    let first = property.chars().next()?;
    if u32::from(first) > 0xFFFF || !first.is_uppercase() {
        return None;
    }
    let lower = first.to_lowercase().next().unwrap_or(first);
    Some(format!("{}.{lower}{}", call.owner, &property[first.len_utf8()..]))
}

impl<'a> Locks<'a> {
    pub(super) fn new(program: &'a Program) -> Locks<'a> {
        Locks {
            program,
            permits: Permits::new(program),
        }
    }

    pub(super) fn locks(&self) -> Vec<Scope> {
        let mut found = Vec::new();
        for flow in self.program.summarised().iter() {
            if flow.def().access & ACC_SYNCHRONIZED != 0 {
                found.push(Scope::whole("synchronized", flow.clone()));
            }
            if !flow.analyzed() {
                continue;
            }
            found.extend((0..flow.len()).filter_map(|index| self.open(flow, index)));
        }
        found
    }

    pub(super) fn commits(&self) -> Vec<Scope> {
        let mut found = Vec::new();
        for flow in self.program.summarised().iter() {
            for index in 0..flow.len() {
                if !flow.analyzed() {
                    break;
                }
                let Some(call) = flow.call(index) else { continue };
                let off = index > 0 && flow.is(index - 1, ICONST_0);
                if &*call.name != "setAutoCommit"
                    || !self.program.index.is_subtype(&call.owner, "java/sql/Connection")
                    || !off
                {
                    continue;
                }
                let connection = "java/sql/Connection";
                let end = Self::last(
                    flow,
                    index,
                    &|at| self.calls(flow, at, connection, &["commit", "rollback"]),
                    &|at| self.calls(flow, at, connection, &["setAutoCommit"]),
                );
                let label = "Connection.setAutoCommit(false)".to_string();
                found.push(Scope {
                    label,
                    flow: flow.clone(),
                    start: index,
                    end,
                });
            }
        }
        found
    }

    fn open(&self, flow: &Rc<MethodFlow>, index: usize) -> Option<Scope> {
        if flow.is(index, MONITORENTER) {
            let end = Self::last(flow, index, &|at| flow.is(at, MONITOREXIT), &|at| {
                flow.is(at, MONITORENTER)
            });
            return Some(Scope {
                label: "synchronized".into(),
                flow: flow.clone(),
                start: index,
                end,
            });
        }
        let call = flow.call(index)?;
        let label = || format!("{}.{}()", simple(&call.owner), call.name);
        for (kind, open, close) in PAIRS {
            let guard = &*call.name == "tryLock" && &*call.desc == "()Z";
            if open.contains(&&*call.name) && !guard && self.program.index.is_subtype(&call.owner, kind) {
                let end = Self::last(flow, index, &|at| self.calls(flow, at, kind, close), &|at| {
                    self.calls(flow, at, kind, open)
                });
                return Some(Scope {
                    label: label(),
                    flow: flow.clone(),
                    start: index,
                    end,
                });
            }
        }
        let semaphore = ACQUIRE.contains(&&*call.name) && self.program.index.is_subtype_of_any(&call.owner, SEMAPHORES);
        if semaphore && self.permits.single(flow, index) {
            let end = Self::last(
                flow,
                index,
                &|at| self.calls(flow, at, &call.owner, &["release"]),
                &|at| self.calls(flow, at, &call.owner, ACQUIRE),
            );
            return Some(Scope {
                label: label(),
                flow: flow.clone(),
                start: index,
                end,
            });
        }
        None
    }

    fn calls(&self, flow: &MethodFlow, at: usize, kind: &str, names: &[&str]) -> bool {
        flow.call(at)
            .is_some_and(|call| names.contains(&&*call.name) && self.program.index.is_subtype(&call.owner, kind))
    }

    /// `Locks.last`: the last close of the same object before it is opened again, or the reopening, or the end.
    fn last(flow: &MethodFlow, open: usize, close: &dyn Fn(usize) -> bool, reopen: &dyn Fn(usize) -> bool) -> usize {
        let opened = object(flow, open);
        let mut end = flow.len().saturating_sub(1);
        let mut found = None;
        for index in open + 1..flow.len() {
            let same = || opened.is_empty() || !opened.is_disjoint(&object(flow, index));
            if reopen(index) && same() {
                end = index;
                break;
            }
            if close(index) && same() {
                found = Some(index);
            }
        }
        found.unwrap_or(end)
    }

    pub(super) fn fill_once(&self, scope: &Scope, site: &Call) -> bool {
        let flow = &scope.flow;
        if !flow.analyzed() {
            return false;
        }
        if site.flow.id != flow.id {
            return self.fills_map(scope, &site.flow);
        }
        let written = self.written(flow, scope.start, scope.end, true);
        let origins = Origins::new(flow);
        let mut index = scope.start;
        while !written.is_empty() && index < site.index {
            let target = flow.jump(index).filter(|_| !flow.is(index, GOTO));
            if target.is_some_and(|target| guards(flow, index, target, site.index)) {
                let mut read = HashSet::new();
                for operand in flow.operands(index) {
                    origins.depends_on(Some(operand), |at| self.state(flow, at, &mut read));
                }
                if !read.is_disjoint(&written) {
                    return true;
                }
            }
            index += 1;
        }
        false
    }

    fn fills_map(&self, scope: &Scope, body: &MethodFlow) -> bool {
        let flow = &scope.flow;
        let fills = |consumer: usize| {
            let Some(call) = flow.call(consumer) else { return false };
            FILLS.contains(&&*call.name)
                && self.program.index.is_subtype(&call.owner, "java/util/Map")
                && object(flow, consumer).iter().any(|key| key.starts_with("field:"))
        };
        self.program.lambdas(flow).iter().any(|lambda| {
            lambda.consumer.is_some_and(|consumer| {
                consumer >= scope.start
                    && consumer <= scope.end
                    && lambda.bodies.iter().any(|inner| inner.id == body.id)
                    && fills(consumer)
            })
        })
    }

    fn written(&self, flow: &MethodFlow, start: usize, end: usize, helpers: bool) -> HashSet<String> {
        let mut keys = HashSet::new();
        for index in start..=end {
            if index >= flow.len() {
                break;
            }
            let field = flow
                .field(index)
                .filter(|_| flow.is(index, PUTFIELD) || flow.is(index, PUTSTATIC));
            if let Some(field) = field.filter(|field| !self.continuation(&field.owner)) {
                keys.insert(format!("{}.{}", field.owner, field.name));
                continue;
            }
            let Some(call) = flow.call(index) else { continue };
            if let Some(property) = accessor(flow, call, "set") {
                keys.insert(property);
            } else if MUTATORS.contains(&&*call.name) {
                let fields = object(flow, index)
                    .into_iter()
                    .filter_map(|key| key.strip_prefix("field:").map(String::from));
                keys.extend(fields);
            } else if helpers && *call.owner == *flow.owner_name() {
                let Some((_, method)) = self.program.index.declared(&call.owner, &call.name, &call.desc) else {
                    continue;
                };
                let helper = self.program.flow(&flow.owner, method);
                if helper.analyzed() {
                    keys.extend(self.written(&helper, 0, helper.len().saturating_sub(1), false));
                }
            }
        }
        keys
    }

    fn continuation(&self, owner: &str) -> bool {
        self.program
            .index
            .is_subtype(owner, "kotlin/coroutines/jvm/internal/BaseContinuationImpl")
    }

    fn state(&self, flow: &MethodFlow, at: usize, read: &mut HashSet<String>) -> bool {
        let field = flow
            .field(at)
            .filter(|_| flow.is(at, GETFIELD) || flow.is(at, GETSTATIC));
        if let Some(field) = field.filter(|field| !self.continuation(&field.owner)) {
            read.insert(format!("{}.{}", field.owner, field.name));
        } else if let Some(property) = flow.call(at).and_then(|call| accessor(flow, call, "get")) {
            read.insert(property);
        }
        false
    }
}
