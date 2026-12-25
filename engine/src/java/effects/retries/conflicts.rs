//! `retries/Conflicts.java`: whether a retry is set up to retry on an optimistic locking conflict.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use std::rc::Rc;

const CONFLICTS: &[&str] = &[
    "org/springframework/dao/OptimisticLockingFailureException",
    "jakarta/persistence/OptimisticLockException",
    "javax/persistence/OptimisticLockException",
    "org/hibernate/StaleObjectStateException",
    "org/hibernate/StaleStateException",
];
const RETRYABLE: &[&str] = &[
    "Lorg/springframework/retry/annotation/Retryable;",
    "Lorg/springframework/resilience/annotation/Retryable;",
];
const EXCEPTIONS: &[&str] = &["retryFor", "include", "includes", "value"];

pub struct Conflicts<'a> {
    program: &'a Program,
}

impl<'a> Conflicts<'a> {
    pub fn new(program: &'a Program) -> Conflicts<'a> {
        Conflicts { program }
    }

    /// Whether the retry operator at the node gets a retry spec that names a conflict.
    pub fn retries(&self, flow: &MethodFlow, origins: &Origins<'_>, retry: &Member, index: usize) -> bool {
        descriptor::argument_count(&retry.desc) > 0 && self.spec_mentions(flow, origins, flow.argument(index, 0), 0)
    }

    fn spec_mentions(
        &self,
        flow: &MethodFlow,
        origins: &Origins<'_>,
        value: Option<Sources<'_>>,
        depth: usize,
    ) -> bool {
        if depth > 3 {
            return false;
        }
        for terminal in origins.identity(value).terminals.items() {
            let at = *terminal as usize;
            let Some(call) = flow.call(at) else { continue };
            if self.program.index.is_project(&call.owner)
                && self.mentions_conflict(self.helper(call).as_deref(), depth + 1)
            {
                return true;
            }
            let names =
                |position: usize| origins.depends_on(flow.argument(at, position), |insn| self.names(flow, insn));
            if (0..descriptor::argument_count(&call.desc)).any(names) {
                return true;
            }
            let made = |lambda: &&crate::java::effects::flow::lambdas::Use| lambda.consumer == Some(at);
            let lambdas = self.program.lambdas(flow);
            if lambdas.iter().filter(made).any(|lambda| {
                lambda
                    .bodies
                    .iter()
                    .any(|body| self.mentions_conflict(Some(body), depth + 1))
            }) {
                return true;
            }
            let receiver = flow.receiver(at).filter(|_| !flow.is(at, INVOKESTATIC));
            if receiver.is_some() && self.spec_mentions(flow, origins, receiver, depth + 1) {
                return true;
            }
        }
        false
    }

    /// Whether the node names a conflict type: `new`, a cast or a check of one, or its class literal.
    fn names(&self, flow: &MethodFlow, index: usize) -> bool {
        let kind = match flow.insn(index).map(|insn| &insn.operand) {
            Some(Operand::Type(desc)) => Some(&**desc),
            Some(Operand::Ldc(Const::Class(name))) if !name.starts_with('[') => Some(&**name),
            _ => None,
        };
        kind.is_some_and(|kind| self.conflict(kind))
    }

    pub fn conflict(&self, kind: &str) -> bool {
        self.program.index.is_subtype_of_any(kind, CONFLICTS)
    }

    fn mentions_conflict(&self, flow: Option<&MethodFlow>, depth: usize) -> bool {
        let Some(flow) = flow else { return false };
        if (0..flow.len()).any(|index| self.names(flow, index)) {
            return true;
        }
        if depth > 3 {
            return false;
        }
        let helper = |index: usize| {
            flow.call(index).is_some_and(|call| {
                self.program.index.is_project(&call.owner)
                    && self.mentions_conflict(self.helper(call).as_deref(), depth + 1)
            })
        };
        if (0..flow.len()).any(helper) {
            return true;
        }
        let lambdas = self.program.lambdas(flow);
        lambdas.iter().any(|lambda| {
            lambda
                .bodies
                .iter()
                .any(|body| self.mentions_conflict(Some(body), depth + 1))
        })
    }

    /// The project method a call runs, when it has a body.
    pub fn helper(&self, call: &Member) -> Option<Rc<MethodFlow>> {
        let (owner, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
        (!program::is_abstract(owner.method(method))).then(|| self.program.flow(&owner, method))
    }

    /// Whether the method has a `@Retryable` that lists a conflict among the exceptions it retries on.
    pub fn conflicting(&self, flow: &MethodFlow) -> bool {
        let method = flow.def();
        let own = method.any_annotation(RETRYABLE);
        let annotation = if own.is_some() || method.access & ACC_PUBLIC == 0 {
            own
        } else {
            flow.owner.class.any_annotation(RETRYABLE)
        };
        let Some(annotation) = annotation else { return false };
        let listed = |name: &&str| {
            annotations::strings(Some(annotation), name)
                .iter()
                .any(|kind| self.conflict(kind))
        };
        EXCEPTIONS.iter().any(listed)
    }
}
