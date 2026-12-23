//! `races/CheckThenWrite.java`: `CheckThenWriteWithoutLock`, a public method of a Spring bean that reads rows,
//! decides on what it read, then writes the same repository, with nothing that keeps another caller from doing
//! the same in between (a strict isolation level, a lock, a transaction template, a locking query, a version).
use super::beans;
use super::repositories::Repositories;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations;
use crate::java::effects::classes::index::{ACC_PUBLIC, ACC_SYNCHRONIZED};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::table::DATABASE;
use crate::java::effects::report::Report;
use crate::java::effects::scopes::{TRANSACTIONAL, word};
use std::sync::Arc;

pub const RULE: &str = "CheckThenWriteWithoutLock";
const WRITES: &[&str] = &["save", "persist", "delete", "remove", "insert", "update", "upsert", "store"];
const READS: &[&str] = &["find", "get", "read", "query", "search", "exists", "count", "is", "has", "load", "fetch"];
const DELETES: &[&str] = &["delete", "remove"];
const OPERATORS: &[&str] = &[
    "org/springframework/transaction/support/TransactionOperations",
    "org/springframework/transaction/reactive/TransactionalOperator",
];

struct Site {
    index: usize,
    call: Arc<Member>,
    repository: String,
}

fn prefixed(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| name.strip_prefix(prefix).is_some_and(word))
}

/// `CheckThenWrite.WRITE`: a name that writes rows.
pub fn writes(name: &str) -> bool {
    name == "merge" || prefixed(name, WRITES)
}

/// Whether an argument or the receiver of the write comes from what the read returned.
fn derived(flow: &MethodFlow, origins: &Origins<'_>, read: &Site, write: &Site) -> bool {
    let from_read = |operand: &&[u32]| origins.depends_on(Some(operand), |source| source == read.index);
    flow.operands(write.index).iter().any(from_read)
}

struct CheckThenWrite<'a> {
    program: &'a Program,
    repositories: Repositories<'a>,
    report: &'a mut Report,
}

pub fn run(program: &Program, report: &mut Report) {
    let mut rule = CheckThenWrite { program, repositories: Repositories::new(program), report };
    for flow in program.entries() {
        let access = flow.def().access;
        let visible = access & ACC_PUBLIC != 0 && access & (ACC_STATIC | ACC_SYNCHRONIZED) == 0;
        if visible && beans::stereotype(&program.index, &flow.owner.class) && flow.analyzed() && !rule.guarded(&flow) {
            rule.check(&flow);
        }
    }
}

impl CheckThenWrite<'_> {
    fn guarded(&self, flow: &MethodFlow) -> bool {
        let transactional = beans::on_method_or_class(&flow.owner.class, flow.def(), TRANSACTIONAL);
        let isolation = annotations::enum_value(transactional, "isolation");
        if isolation == Some("SERIALIZABLE") || isolation == Some("REPEATABLE_READ") {
            return true;
        }
        let operator =
            |at: usize| flow.call(at).is_some_and(|call| self.program.index.is_subtype_of_any(&call.owner, OPERATORS));
        (0..flow.len()).any(|at| flow.is(at, MONITORENTER) || operator(at))
    }

    fn check(&mut self, flow: &MethodFlow) {
        let (mut reads, mut written) = (Vec::new(), Vec::new());
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            if self.program.kinds.direct(&call.owner, &call.name, &call.desc) != Some(DATABASE) {
                continue;
            }
            let Some(repository) = self.repositories.receiver(flow, index) else { continue };
            let site = Site { index, call: call.clone(), repository };
            if writes(&call.name) {
                written.push(site);
            } else if prefixed(&call.name, READS) {
                reads.push(site);
            }
        }
        let origins = Origins::new(flow);
        for read in &reads {
            if self.repositories.locked(&read.call, &read.repository) {
                continue;
            }
            for write in &written {
                let ordered = write.index > read.index && self.repositories.same(&read.repository, &write.repository);
                let purge = ordered && self.purges_what_was_read(flow, &origins, read, write);
                if ordered && !purge && self.decided(flow, &origins, read, write) {
                    self.add(flow, read, &write.call, flow, write.index);
                }
            }
            self.lazy_writes(flow, &origins, read);
        }
    }

    /// Deleting the rows the read returned, with no other write after the read: two callers that race delete the
    /// same rows, so nothing is lost or written twice.
    fn purges_what_was_read(&self, flow: &MethodFlow, origins: &Origins<'_>, read: &Site, write: &Site) -> bool {
        let deletes = |name: &str| prefixed(name, DELETES);
        let other_write = |at: usize| {
            flow.call(at).is_some_and(|call| {
                let database = self.program.kinds.direct(&call.owner, &call.name, &call.desc) == Some(DATABASE);
                database && writes(&call.name) && !deletes(&call.name)
            })
        };
        deletes(&write.call.name) && derived(flow, origins, read, write) && !(read.index + 1..flow.len()).any(other_write)
    }

    fn decided(&self, flow: &MethodFlow, origins: &Origins<'_>, read: &Site, write: &Site) -> bool {
        let jumps = self.deciding_jumps(flow, origins, read.index, write.index);
        let derived = derived(flow, origins, read, write);
        let versioned = self.repositories.versioned(self.repositories.entity(&write.repository).as_deref());
        jumps.iter().any(|jump| !derived || (!versioned && !self.absence(flow, origins, *jump, read.index)))
    }

    fn deciding_jumps(&self, flow: &MethodFlow, origins: &Origins<'_>, read: usize, write: usize) -> Vec<usize> {
        let branch = |index: usize| {
            (flow.jump(index).is_some() && !flow.is(index, GOTO))
                || flow.is(index, TABLESWITCH)
                || flow.is(index, LOOKUPSWITCH)
        };
        let from_read = |operand: &&[u32]| origins.depends_on(Some(operand), |source| source == read);
        (read + 1..write).filter(|index| branch(*index) && flow.operands(*index).iter().any(from_read)).collect()
    }

    fn absence(&self, flow: &MethodFlow, origins: &Origins<'_>, jump: usize, read: usize) -> bool {
        let opcode = flow.opcode(jump);
        let null_test = opcode == i32::from(IFNULL) || opcode == i32::from(IFNONNULL);
        let flag_test = opcode == i32::from(IFEQ) || opcode == i32::from(IFNE);
        let size_test = (i32::from(IFLT)..=i32::from(IFLE)).contains(&opcode) && !flag_test;
        if !null_test && !flag_test && !size_test {
            return false;
        }
        for operand in flow.operands(jump) {
            for terminal in origins.identity(Some(operand)).terminals.items() {
                if !self.present(flow, origins, *terminal as usize, read, flag_test, size_test) {
                    return false;
                }
            }
        }
        true
    }

    fn present(
        &self,
        flow: &MethodFlow,
        origins: &Origins<'_>,
        terminal: usize,
        read: usize,
        flag_test: bool,
        size_test: bool,
    ) -> bool {
        if terminal == read {
            return !flag_test && !size_test;
        }
        let Some(call) = flow.call(terminal) else { return false };
        let of_read = || origins.identity(flow.receiver(terminal)).terminals.contains(read as u32);
        if self.program.index.is_subtype(&call.owner, "java/util/Collection") {
            let counted = if flag_test { &*call.name == "isEmpty" } else { size_test && &*call.name == "size" };
            if counted {
                return of_read();
            }
        }
        if &*call.owner != "java/util/Optional" {
            return false;
        }
        let test = &*call.name == "isPresent" || &*call.name == "isEmpty";
        let unwrap = ["orElse", "orElseGet", "get"].contains(&&*call.name);
        (if flag_test { test } else { unwrap }) && of_read()
    }

    fn lazy_writes(&mut self, flow: &MethodFlow, origins: &Origins<'_>, read: &Site) {
        for lambda in self.program.lambdas(flow).iter() {
            let Some(consumer) = lambda.consumer.filter(|consumer| *consumer > read.index) else { continue };
            let Some(call) = flow.call(consumer) else { continue };
            if &*call.name != "orElseGet" || !origins.depends_on(flow.receiver(consumer), |source| source == read.index)
            {
                continue;
            }
            for body in &lambda.bodies {
                for index in 0..body.len() {
                    let Some(write) = body.call(index).filter(|call| writes(&call.name) && body.analyzed()) else {
                        continue;
                    };
                    let repository = self.repositories.receiver(body, index);
                    if repository.is_some_and(|repository| self.repositories.same(&read.repository, &repository)) {
                        self.add(flow, read, write, body, index);
                    }
                }
            }
        }
    }

    fn add(&mut self, entry: &MethodFlow, read: &Site, write: &Member, at: &MethodFlow, index: usize) {
        let read_label = summaries::label(&read.call.owner, &read.call.name, &read.call.desc);
        let write_label = summaries::label(&write.owner, &write.name, &write.desc);
        let detail = format!("{}|{read_label}|{write_label}", entry.name);
        let extra = vec![("read", read_label.into()), ("write", write_label.into())];
        self.report.add(RULE, at, index, detail, extra);
    }
}
