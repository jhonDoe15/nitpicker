//! `writes/Events.java`: rows written, messages sent and events published, with what the listeners of a Spring
//! event do; a message sent after a commit, or by a listener that runs after one, is "deferred".
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::{Sum, Summaries};
use crate::java::effects::kinds::table::{self, DATABASE, MESSAGE as MESSAGE_KIND};
use crate::java::effects::kinds::targets::Call;
use fancy_regex::Regex;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

pub const WRITE: &str = "write";
pub const MESSAGE: &str = "message";
pub const DEFERRED: &str = "deferred";
static WRITES: LazyLock<Regex> = LazyLock::new(|| {
    table::whole(concat!(
        r"save\w*|persist\w*|merge|remove\w*|delete\w*|insert\w*|update\w*|upsert\w*|batchUpdate|executeUpdate|",
        r"executeLargeUpdate|executeBatch|bulk\w*|put\w*|replace\w*|set|hset|increment\w*|store\w*"
    ))
});
const SYNC_LISTENER: &str = "Lorg/springframework/context/event/EventListener;";
const TRANSACTION_LISTENER: &str = "Lorg/springframework/transaction/event/TransactionalEventListener;";
const SYNCHRONIZATION: &str = "org/springframework/transaction/support/TransactionSynchronization";
const PUBLISHER: &str = "org/springframework/context/ApplicationEventPublisher";

pub struct Listener {
    pub owner: Arc<Loaded>,
    pub method: usize,
    events: Vec<String>,
    pub deferred: bool,
    /// Whether a SpEL condition decides which events of the type it gets.
    pub conditional: bool,
}

pub struct Events {
    listeners: Vec<Listener>,
}

/// `Events.typeOf`: the class a node makes or gives, other than `Object`.
fn type_of(flow: &MethodFlow, at: usize) -> Option<&str> {
    let insn = flow.insn(at)?;
    let kind = match &insn.operand {
        Operand::Type(desc) if insn.opcode == NEW => (!desc.starts_with('[')).then_some(&**desc),
        Operand::Method(call) => object_name(descriptor::returns(&call.desc)),
        Operand::Field(field) => object_name(&field.desc),
        _ => None,
    };
    kind.filter(|kind| *kind != "java/lang/Object")
}

fn listener(owner: &Arc<Loaded>, at: usize) -> Option<Listener> {
    let method = owner.method(at);
    let transactional = method.annotation(TRANSACTION_LISTENER);
    let annotation = transactional.or_else(|| method.annotation(SYNC_LISTENER))?;
    let mut events = annotations::strings(Some(annotation), "classes");
    events.extend(annotations::strings(Some(annotation), "value"));
    if events.is_empty() {
        events.extend(
            descriptor::arguments(&method.desc)
                .first()
                .and_then(|first| object_name(first))
                .map(String::from),
        );
    }
    let phase = annotations::enum_value(Some(annotation), "phase");
    let deferred = transactional.is_some() && phase != Some("BEFORE_COMMIT");
    let conditional = annotations::value(Some(annotation), "condition").is_some();
    Some(Listener {
        owner: owner.clone(),
        method: at,
        events,
        deferred,
        conditional,
    })
}

impl Events {
    pub fn new(program: &Program) -> Events {
        let mut listeners = Vec::new();
        for node in program.index.project_classes() {
            listeners.extend((0..node.class.methods.len()).filter_map(|at| listener(node, at)));
        }
        Events { listeners }
    }

    /// `Events.direct`, the classifier.
    pub fn direct(&self, program: &Program, summaries: &Summaries, call: &Call) -> Option<Sum> {
        let target = &call.target;
        let label = || summaries::label(&target.owner, &target.name, &target.desc);
        if Events::publishes(program, call) {
            return Some(self.dispatch(program, summaries, call, label()));
        }
        let kind = program.kinds.direct(&target.owner, &target.name, &target.desc);
        let one = |kind: &str| Some(Sum(vec![(kind.to_string(), Rc::new(vec![label()]))]));
        if kind == Some(DATABASE) && WRITES.is_match(&target.name).unwrap_or(false) {
            return one(WRITE);
        }
        if kind == Some(MESSAGE_KIND) {
            return one(if self.after_commit(program, &call.flow) {
                DEFERRED
            } else {
                MESSAGE
            });
        }
        kind.map(|_| Sum::default())
    }

    /// Whether the method is a transaction synchronization's `afterCommit` or `afterCompletion`.
    pub fn after_commit(&self, program: &Program, flow: &MethodFlow) -> bool {
        let name = &*flow.def().name;
        (name == "afterCommit" || name == "afterCompletion")
            && program.index.is_subtype(flow.owner_name(), SYNCHRONIZATION)
    }

    fn dispatch(&self, program: &Program, summaries: &Summaries, call: &Call, label: String) -> Sum {
        let mut found = Sum::default();
        for listener in self.receiving(program, call) {
            let (owner, method) = (&listener.owner.class.name, listener.owner.method(listener.method));
            let handler = summaries::label(owner, &method.name, &method.desc);
            for (kind, path) in summaries.of(program, owner, &method.name, &method.desc).0 {
                let published = kind != WRITE;
                if listener.deferred && !published {
                    continue;
                }
                let key = if listener.deferred { DEFERRED.to_string() } else { kind };
                if !found.contains(&key) {
                    let full = [label.clone(), handler.clone()]
                        .into_iter()
                        .chain(path.iter().cloned())
                        .collect();
                    found.0.push((key, Rc::new(full)));
                }
            }
        }
        found
    }

    /// Whether the call publishes a Spring event.
    pub fn publishes(program: &Program, call: &Call) -> bool {
        &*call.target.name == "publishEvent" && program.index.is_subtype(&call.target.owner, PUBLISHER)
    }

    /// The listeners of the event a `publishEvent` call sends.
    pub fn receiving<'a>(&'a self, program: &'a Program, call: &Call) -> impl Iterator<Item = &'a Listener> {
        let event = Self::event_type(call);
        self.listeners.iter().filter(move |listener| {
            let events: Vec<&str> = listener.events.iter().map(String::as_str).collect();
            event
                .as_deref()
                .is_some_and(|event| program.index.is_subtype_of_any(event, &events))
        })
    }

    /// The class of the event a `publishEvent` call sends.
    fn event_type(call: &Call) -> Option<String> {
        let flow = &call.flow;
        if flow.call(call.index).is_none() || !flow.analyzed() {
            return None;
        }
        let identity = Origins::new(flow).identity(flow.argument(call.index, 0));
        if let Some(kind) = identity
            .terminals
            .items()
            .iter()
            .find_map(|terminal| type_of(flow, *terminal as usize))
        {
            return Some(kind.to_string());
        }
        let parameters = descriptor::arguments(&flow.def().desc);
        let given = |(position, parameter): (usize, &&str)| {
            let named = object_name(parameter).filter(|_| identity.parameters.contains(flow.parameter_slot(position)));
            named.map(String::from)
        };
        parameters.iter().enumerate().find_map(given)
    }
}
