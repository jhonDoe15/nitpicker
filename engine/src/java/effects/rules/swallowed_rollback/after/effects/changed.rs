//! What some nodes of a method change: fields, and objects by the place the method has them from.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{IASTORE, INVOKESTATIC, PUTFIELD, PUTSTATIC, SASTORE};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_BRIDGE;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;
use std::rc::Rc;

/// The first word of the names of methods that only read.
const READS: &[&str] = &[
    "get", "is", "has", "size", "contains", "equals", "hashCode", "toString", "to", "find", "load",
];
/// Libraries that only write a log or a metric.
const LOGS: &[&str] = &[
    "org/slf4j/",
    "java/util/logging/",
    "java/lang/System$Logger",
    "java/io/PrintStream",
    "org/apache/logging/",
    "org/apache/log4j/",
    "org/apache/commons/logging/",
    "org/jboss/logging/",
    "ch/qos/logback/",
    "com/google/common/flogger/",
    "io/github/oshai/kotlinlogging/",
    "mu/",
    "io/micrometer/",
    "io/opentelemetry/",
    "io/prometheus/",
    "com/codahale/metrics/",
];
/// Values nothing can be changed in.
const FIXED: &[&str] = &[
    "java/lang/",
    "java/math/",
    "java/time/",
    "java/util/UUID",
    "java/util/Optional",
];

/// An object as two places of a method see it.
#[derive(PartialEq, Eq, Hash, Clone)]
pub enum Key {
    Node(u32),
    Parameter(u32),
    /// By the class that declares the field and its name.
    Field(String),
}

/// The key of a field, whatever class below the one that declares it the code names.
pub fn field(program: &Program, field: &Member) -> Key {
    let mut owner = field.owner.to_string();
    while let Some(node) = program.index.node(&owner) {
        let above = node
            .class
            .super_name
            .as_deref()
            .filter(|above| program.index.node(above).is_some());
        match above.filter(|_| !node.class.fields.iter().any(|one| one.name == field.name)) {
            Some(above) => owner = above.to_string(),
            None => break,
        }
    }
    Key::Field(format!("{owner}.{}", field.name))
}

pub fn keys(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Vec<Key> {
    let identity = Origins::new(flow).identity(value);
    let node = |at: &u32| match flow.field(*at as usize) {
        Some(one) => field(program, one),
        None => Key::Node(*at),
    };
    let parameters = identity.parameters.items().iter().map(|slot| Key::Parameter(*slot));
    identity.terminals.items().iter().map(node).chain(parameters).collect()
}

/// Objects that show the failure. `fields` are those in fields that a call was made on, which may be services: only
/// a condition on them counts.
#[derive(Default, Clone)]
pub struct Changed {
    pub keys: HashSet<Key>,
    pub fields: HashSet<Key>,
}

impl Changed {
    /// The fields among them. An object sees those of its own in all its methods.
    pub fn of_the_object(&self) -> Changed {
        let named = |keys: &HashSet<Key>| {
            keys.iter()
                .filter(|key| matches!(key, Key::Field(_)))
                .cloned()
                .collect()
        };
        Changed {
            keys: named(&self.keys),
            fields: named(&self.fields),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.fields.is_empty()
    }

    /// Whether the value is one of the objects, or is read from one.
    pub fn shows(&self, program: &Program, flow: &MethodFlow, value: Sources<'_>) -> bool {
        let holds = |key: Key| self.keys.contains(&key) || self.fields.contains(&key);
        Origins::new(flow).depends_on(Some(value), |node| {
            let stored = |node| flow.local(node).is_some_and(|stores| !stores.is_empty());
            holds(Key::Node(node as u32))
                || flow.field(node).is_some_and(|one| holds(field(program, one)))
                || (origins::is_load(flow, node)
                    && !stored(node)
                    && flow.var(node).is_some_and(|slot| holds(Key::Parameter(slot))))
        })
    }
}

/// Whether the name begins with one of the words that stand for a read: `isOpen` does, `issue` does not.
fn reads(name: &str) -> bool {
    let word = |rest: &str| !rest.starts_with(|next: char| next.is_ascii_lowercase());
    name == "<init>" || READS.iter().any(|read| name.strip_prefix(read).is_some_and(word))
}

fn logs(class: &str) -> bool {
    LOGS.iter().any(|library| class.starts_with(library))
}

/// The fields that a method of the same object stores to.
fn own_stores(program: &Program, flow: &MethodFlow, at: usize) -> Vec<Key> {
    called(program, flow, at).map_or(Vec::new(), |body| stores(program, &body))
}

fn called(program: &Program, flow: &MethodFlow, at: usize) -> Option<Rc<MethodFlow>> {
    let call = flow.call(at)?;
    let (owner, method) = program.declaration(&call.owner, &call.name, &call.desc)?;
    (owner.method(method).access & ACC_BRIDGE == 0).then(|| program.flow(&owner, method))
}

fn stores(program: &Program, body: &MethodFlow) -> Vec<Key> {
    let stores = (0..body.len()).filter(|at| body.is(*at, PUTFIELD) || body.is(*at, PUTSTATIC));
    stores
        .filter_map(|at| body.field(at).map(|one| field(program, one)))
        .collect()
}

/// The state that the call changes in its object: the fields its method stores to and the collections in fields
/// that it changes.
pub fn state(program: &Program, flow: &MethodFlow, at: usize) -> Vec<Key> {
    let Some(body) = called(program, flow, at) else {
        return Vec::new();
    };
    let mut found = stores(program, &body);
    for at in 0..body.len() {
        if body
            .call(at)
            .is_some_and(|call| call.owner.starts_with("java/util/") && !reads(&call.name))
        {
            found.extend(
                keys(program, &body, body.receiver(at))
                    .into_iter()
                    .filter(|key| matches!(key, Key::Field(_))),
            );
        }
    }
    found
}

/// The objects the nodes change: by a store to a field or an array, or by a call on them or with them.
pub fn changes(program: &Program, flow: &MethodFlow, nodes: &[bool]) -> Changed {
    let mut found = Changed::default();
    let instance = flow.def().access & ACC_STATIC == 0;
    let this = |key: &Key| instance && *key == Key::Parameter(0);
    for at in (0..flow.len()).filter(|at| nodes[*at]) {
        if let Some(field) = flow
            .field(at)
            .filter(|_| flow.is(at, PUTFIELD) || flow.is(at, PUTSTATIC))
        {
            found.keys.insert(self::field(program, field));
        }
        let operands = flow.operands(at);
        if flow.is(at, PUTFIELD) || (i32::from(IASTORE)..=i32::from(SASTORE)).contains(&flow.opcode(at)) {
            let target = keys(program, flow, operands.first().copied());
            found.keys.extend(target.into_iter().filter(|key| !this(key)));
        }
        let Some(call) = flow.call(at) else { continue };
        if reads(&call.name) || logs(&call.owner) {
            continue;
        }
        let receiver = usize::from(!flow.is(at, INVOKESTATIC));
        let kinds = descriptor::arguments(&call.desc);
        for (position, operand) in operands.iter().enumerate() {
            let kind = position
                .checked_sub(receiver)
                .and_then(|argument| kinds.get(argument).copied());
            let class = kind.map_or(Some(&*call.owner), descriptor::object_name);
            let fixed = |class: &str| !class.contains("StringBu") && FIXED.iter().any(|one| class.starts_with(one));
            if class.is_none_or(fixed) {
                continue;
            }
            for key in keys(program, flow, Some(operand)) {
                match key {
                    key if this(&key) => {
                        found.keys.extend(own_stores(program, flow, at));
                    }
                    Key::Field(_) => {
                        found.fields.insert(key);
                    }
                    key => {
                        found.keys.insert(key);
                    }
                }
            }
        }
    }
    found
}
