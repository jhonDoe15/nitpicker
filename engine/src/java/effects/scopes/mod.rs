//! `scopes/Scopes.java`: the stretches of code that hold something while they run: a transaction (an annotated
//! method, a callback of a transaction template, a connection without auto-commit), a lock, or a retry (an
//! annotated method, a callback of a retry library, the attempts of a retry loop); and the calls that run inside.
mod loaders;
mod locks;
mod permits;

use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::GETFIELD;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations;
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_PRIVATE, ACC_PUBLIC, ACC_SYNTHETIC};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::kinds::summaries::{self, Call};
use locks::Locks;
use std::collections::HashSet;
use std::rc::Rc;

pub(crate) const TRANSACTIONAL: &[&str] = &[
    "Lorg/springframework/transaction/annotation/Transactional;",
    "Ljakarta/transaction/Transactional;",
    "Ljavax/transaction/Transactional;",
];
const SUSPENDED: &[&str] = &["NOT_SUPPORTED", "NEVER"];
const CALLBACKS: &[(&str, &[&str])] = &[
    (
        "org/springframework/transaction/support/TransactionOperations",
        &["execute", "executeWithoutResult"],
    ),
    (
        "org/springframework/transaction/support/TransactionOperationsExtensionsKt",
        &["executeWithoutResult"],
    ),
    (
        "org/springframework/transaction/reactive/TransactionalOperator",
        &["execute", "executeAndAwait"],
    ),
    (
        "org/jetbrains/exposed/sql/transactions/ThreadLocalTransactionManagerKt",
        &["transaction", "transaction$default"],
    ),
    (
        "org/jetbrains/exposed/v1/jdbc/transactions/TransactionApiKt",
        &["transaction", "transaction$default"],
    ),
];
pub(super) const RETRYABLE: &[&str] = &[
    "Lorg/springframework/retry/annotation/Retryable;",
    "Lorg/springframework/resilience/annotation/Retryable;",
    "Lio/github/resilience4j/retry/annotation/Retry;",
];
/// The retry callers and the method names that take the callback: whole names, or a prefix with any word
/// characters after it.
const RETRY_CALLS: &[(&str, &[&str], &[&str])] = &[
    ("io/github/resilience4j/retry/Retry", &[], &["decorate", "execute"]),
    (
        "io/github/resilience4j/kotlin/retry/RetryKt",
        &[],
        &["decorate", "execute"],
    ),
    ("org/springframework/retry/RetryOperations", &["execute"], &[]),
    (
        "org/springframework/core/retry/RetryOperations",
        &["execute", "invoke"],
        &[],
    ),
    ("dev/failsafe/FailsafeExecutor", &[], &["get", "run", "compose"]),
    ("net/jodah/failsafe/FailsafeExecutor", &[], &["get", "run"]),
];
const DEPTH: usize = 6;

/// `Scopes.Scope`: the nodes `start` to `end` of a method.
pub struct Scope {
    pub label: String,
    pub flow: Rc<MethodFlow>,
    pub start: usize,
    pub end: usize,
}

impl Scope {
    fn whole(label: &str, flow: Rc<MethodFlow>) -> Scope {
        let end = flow.len().saturating_sub(1);
        Scope {
            label: label.to_string(),
            flow,
            start: 0,
            end,
        }
    }
}

pub struct Scopes<'a> {
    program: &'a Program,
    walker: Walker<'a>,
    locks: Locks<'a>,
}

/// Whether the text is all ASCII word characters (Java's `\w`), the rest of a name after a prefix.
pub fn word(text: &str) -> bool {
    text.chars().all(|unit| unit.is_ascii_alphanumeric() || unit == '_')
}

/// `Scopes.simple`: the type's name without its package, nested classes joined with a dot.
pub(super) fn simple(kind: &str) -> String {
    kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".")
}

fn retry_name(name: &str, whole: &[&str], prefixes: &[&str]) -> bool {
    let prefixed = |prefix: &&str| name.strip_prefix(*prefix).is_some_and(word);
    whole.contains(&name) || prefixes.iter().any(prefixed)
}

/// Whether the instruction names Failsafe's `RetryPolicy`.
fn retry_policy(flow: &MethodFlow, index: usize) -> bool {
    let text = match flow.insn(index).map(|insn| &insn.operand) {
        Some(Operand::Method(call)) => format!("{}{}", call.owner, call.desc),
        Some(Operand::Type(desc)) => desc.to_string(),
        Some(Operand::Field(field)) => field.desc.to_string(),
        _ => String::new(),
    };
    text.contains("failsafe/RetryPolicy")
}

fn mentions_retry_policy(flow: &MethodFlow) -> bool {
    (0..flow.len()).any(|index| retry_policy(flow, index))
}

/// `Scopes.annotated`: an annotation on a method a proxy can intercept, or on its class when it is public.
pub(super) fn annotated<'a>(owner: &'a ClassFile, method: &'a Method, descs: &[&str]) -> Option<&'a Annotation> {
    let generated = ACC_SYNTHETIC | ACC_BRIDGE | ACC_STATIC | ACC_PRIVATE;
    if method.access & generated != 0 || method.name.starts_with('<') {
        return None;
    }
    let own = annotations::find_any(descs, &method.visible_annotations, &method.invisible_annotations);
    if own.is_some() || method.access & ACC_PUBLIC == 0 {
        return own;
    }
    annotations::find_any(descs, &owner.visible_annotations, &owner.invisible_annotations)
}

fn active(annotation: &Annotation) -> bool {
    let suspended =
        |name: &str| annotations::enum_value(Some(annotation), name).is_some_and(|v| SUSPENDED.contains(&v));
    !suspended("propagation") && !suspended("value")
}

/// Whether the call runs the function object it is given again when it fails.
pub(super) fn retrying(program: &Program, call: &Member) -> bool {
    let matches = |(kind, whole, prefixes): &&(&str, &[&str], &[&str])| {
        retry_name(&call.name, whole, prefixes) && program.index.is_subtype(&call.owner, kind)
    };
    RETRY_CALLS.iter().any(|entry| matches(&entry))
}

impl<'a> Scopes<'a> {
    pub fn new(program: &'a Program) -> Scopes<'a> {
        Scopes {
            program,
            walker: Walker::new(program, false),
            locks: Locks::new(program),
        }
    }

    fn consumer_call<'f>(flow: &'f MethodFlow, consumer: Option<usize>) -> Option<&'f std::sync::Arc<Member>> {
        consumer.and_then(|at| flow.call(at))
    }

    pub fn transactions(&self) -> Vec<Scope> {
        let mut found = Vec::new();
        for flow in self.program.summarised().iter() {
            if annotated(&flow.owner.class, flow.def(), TRANSACTIONAL).is_some_and(active) {
                found.push(Scope::whole("@Transactional", flow.clone()));
            }
            for lambda in self.program.lambdas(flow).iter() {
                let Some(call) = Self::consumer_call(flow, lambda.consumer) else {
                    continue;
                };
                if self.callback(call) {
                    let label = summaries::label(&call.owner, &call.name, &call.desc);
                    found.push(Scope {
                        label,
                        flow: flow.clone(),
                        start: lambda.index,
                        end: lambda.index,
                    });
                }
            }
        }
        found.extend(self.locks.commits());
        found
    }

    /// Whether the scope surely has a transaction of its own or its caller's that may write: an annotated method is
    /// neither read-only nor content without a transaction.
    pub fn writes(scope: &Scope) -> bool {
        let flow = &scope.flow;
        let declared = || annotated(&flow.owner.class, flow.def(), TRANSACTIONAL);
        let Some(annotation) = (scope.end > scope.start).then(declared) else {
            return true;
        };
        let read_only = matches!(annotations::value(annotation, "readOnly"), Some(Element::Boolean(true)));
        let supports = |name: &str| annotations::enum_value(annotation, name) == Some("SUPPORTS");
        !read_only && !supports("propagation") && !supports("value")
    }

    pub fn locks(&self) -> Vec<Scope> {
        self.locks.locks()
    }

    /// A whole `synchronized` method only a memoizing supplier runs (`loaders.rs`).
    pub fn memoized_loader(&self, scope: &Scope) -> bool {
        scope.start == 0 && loaders::memoized_loader(self.program, &scope.flow)
    }

    pub fn fill_once(&self, scope: &Scope, site: &Call) -> bool {
        self.locks.fill_once(scope, site)
    }

    pub fn retries(&self) -> Vec<Scope> {
        let mut found = Vec::new();
        for flow in self.program.summarised().iter() {
            if let Some(annotation) = annotated(&flow.owner.class, flow.def(), RETRYABLE) {
                let desc = &annotation.desc;
                let label = format!(
                    "@{}",
                    desc[desc.rfind('/').map_or(0, |slash| slash + 1)..].replace(';', "")
                );
                found.push(Scope::whole(&label, flow.clone()));
            }
            for lambda in self.program.lambdas(flow).iter() {
                let Some(call) = Self::consumer_call(flow, lambda.consumer) else {
                    continue;
                };
                let at = lambda.consumer.unwrap_or_default();
                if retrying(self.program, call) && self.with_retry_policy(flow, at, call) {
                    let label = summaries::label(&call.owner, &call.name, &call.desc);
                    found.push(Scope {
                        label,
                        flow: flow.clone(),
                        start: lambda.index,
                        end: lambda.index,
                    });
                }
            }
            if !flow.analyzed() {
                continue;
            }
            for found_loop in self.program.loops(flow).iter() {
                for (from, to) in &found_loop.attempts {
                    let end = to.wrapping_sub(1);
                    found.push(Scope {
                        label: "retry loop".into(),
                        flow: flow.clone(),
                        start: *from,
                        end,
                    });
                }
            }
        }
        found
    }

    /// The calls inside a scope, and those of the function objects made there that run before it ends.
    pub fn sites(&self, scope: &Scope) -> Vec<Call> {
        let mut found = Vec::new();
        self.collect(&scope.flow, scope.start, scope.end, &mut found, &mut HashSet::new(), 0);
        found
    }

    fn collect(
        &self,
        flow: &Rc<MethodFlow>,
        start: usize,
        end: usize,
        found: &mut Vec<Call>,
        seen: &mut HashSet<usize>,
        depth: usize,
    ) {
        if depth > DEPTH || !seen.insert(flow.id) {
            return;
        }
        for index in start..=end.min(flow.len().saturating_sub(1)) {
            if let Some(call) = flow.call(index).filter(|_| index < flow.len()) {
                found.push(Call {
                    flow: flow.clone(),
                    index,
                    target: call.clone(),
                });
            }
        }
        for lambda in self.program.lambdas(flow).iter() {
            let inside = lambda.index >= start && lambda.index <= end;
            if !inside || self.walker.detached(flow, lambda) {
                continue;
            }
            if let Some(target) = &lambda.reference {
                found.push(Call {
                    flow: flow.clone(),
                    index: lambda.index,
                    target: target.clone(),
                });
            }
            for body in &lambda.bodies {
                self.collect(body, 0, body.len().saturating_sub(1), found, seen, depth + 1);
            }
        }
    }

    fn with_retry_policy(&self, flow: &MethodFlow, consumer: usize, call: &Member) -> bool {
        if !call.owner.ends_with("/FailsafeExecutor") || !flow.analyzed() {
            return true;
        }
        let mut fields = Vec::new();
        let direct = Origins::new(flow).depends_on(flow.receiver(consumer), |at| {
            if flow.is(at, GETFIELD) {
                fields.push(at);
            }
            retry_policy(flow, at)
        });
        direct || mentions_retry_policy(flow) || fields.iter().any(|at| self.assigned_with_policy(flow, *at))
    }

    fn assigned_with_policy(&self, flow: &MethodFlow, read: usize) -> bool {
        let Some(field) = flow.field(read) else { return false };
        let puts = |other: &MethodFlow| {
            let put = |at: usize| flow_put(other, at).is_some_and(|written| written.name == field.name);
            (0..other.len()).any(put)
        };
        if self
            .program
            .bodies(&flow.owner)
            .iter()
            .any(|other| puts(other) && mentions_retry_policy(other))
        {
            return true;
        }
        let constructors = flow
            .owner
            .class
            .methods
            .iter()
            .enumerate()
            .filter(|(_, method)| &*method.name == "<init>");
        constructors
            .map(|(at, _)| self.program.flow(&flow.owner, at))
            .any(|init| mentions_retry_policy(&init))
    }

    /// Whether the call goes to a method that suspends the transaction around it.
    pub fn suspends(&self, site: &Call) -> bool {
        let target = &site.target;
        let Some((owner, method)) = self.program.declaration(&target.owner, &target.name, &target.desc) else {
            return false;
        };
        annotated(&owner.class, owner.method(method), TRANSACTIONAL).is_some_and(|annotation| !active(annotation))
    }

    fn callback(&self, call: &Member) -> bool {
        let names = |(kind, names): &&(&str, &[&str])| {
            names.contains(&&*call.name) && self.program.index.is_subtype(&call.owner, kind)
        };
        CALLBACKS.iter().any(|entry| names(&entry))
    }
}

/// The field a `putfield` at the node writes.
fn flow_put(flow: &MethodFlow, at: usize) -> Option<&std::sync::Arc<Member>> {
    flow.field(at)
        .filter(|_| flow.is(at, crate::java::bytecode::code::opcodes::PUTFIELD))
}
