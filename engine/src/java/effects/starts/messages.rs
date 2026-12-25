//! A message sent to a destination that a listener of the same code reads: the listener runs after the send is
//! done. Only destinations written in the code are matched, as a text or as the same `@Value` placeholder.
use super::{Start, started, values};
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GETFIELD, GETSTATIC, NEW, PUTFIELD};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::summaries::{self, Call, Sum};
use std::rc::Rc;
use std::sync::Arc;

const VALUE: &str = "Lorg/springframework/beans/factory/annotation/Value;";
const RECORD: &str = "org/apache/kafka/clients/producer/ProducerRecord";
const RABBIT_TEMPLATE: &str = "org/springframework/amqp/rabbit/core/RabbitTemplate";

#[derive(Clone, Copy, PartialEq)]
enum Broker {
    Kafka,
    Jms,
    Rabbit,
    Sqs,
}

const SENDERS: &[(Broker, &str, &[&str])] = &[
    (
        Broker::Kafka,
        "org/springframework/kafka/core/KafkaOperations",
        &["send"],
    ),
    (
        Broker::Jms,
        "org/springframework/jms/core/JmsOperations",
        &["send", "convertAndSend"],
    ),
    (
        Broker::Rabbit,
        "org/springframework/amqp/core/AmqpTemplate",
        &["send", "convertAndSend"],
    ),
    (
        Broker::Sqs,
        "io/awspring/cloud/sqs/operations/SqsOperations",
        &["send", "sendAsync"],
    ),
];

/// The listener annotation, the one that repeats it, the elements that name destinations and, for one on a class,
/// the annotation of its handler methods.
struct Kind {
    broker: Broker,
    one: &'static str,
    many: &'static str,
    elements: &'static [&'static str],
    handler: &'static str,
}

const KINDS: &[Kind] = &[
    Kind {
        broker: Broker::Kafka,
        one: "Lorg/springframework/kafka/annotation/KafkaListener;",
        many: "Lorg/springframework/kafka/annotation/KafkaListeners;",
        elements: &["topics"],
        handler: "Lorg/springframework/kafka/annotation/KafkaHandler;",
    },
    Kind {
        broker: Broker::Jms,
        one: "Lorg/springframework/jms/annotation/JmsListener;",
        many: "Lorg/springframework/jms/annotation/JmsListeners;",
        elements: &["destination"],
        handler: "",
    },
    Kind {
        broker: Broker::Rabbit,
        one: "Lorg/springframework/amqp/rabbit/annotation/RabbitListener;",
        many: "Lorg/springframework/amqp/rabbit/annotation/RabbitListeners;",
        elements: &["queues"],
        handler: "Lorg/springframework/amqp/rabbit/annotation/RabbitHandler;",
    },
    Kind {
        broker: Broker::Sqs,
        one: "Lio/awspring/cloud/sqs/annotation/SqsListener;",
        many: "",
        elements: &["value", "queueNames"],
        handler: "",
    },
];

struct Listener {
    broker: Broker,
    destination: String,
    owner: Arc<Loaded>,
    /// The method that runs; `None` when a class has several handlers and the payload picks one.
    method: Option<usize>,
}

pub struct Messages {
    listeners: Vec<Listener>,
    /// Whether the code changes the exchange a `RabbitTemplate` sends to, so a routing key is no queue name.
    exchange_set: bool,
}

/// `${key:fallback}` as `${key}`; `None` for a text decided when the program runs, or one that only holds
/// placeholders among other text.
fn destination(text: &str) -> Option<String> {
    if text.is_empty() || text.contains("#{") {
        return None;
    }
    if !text.contains("${") {
        return Some(text.to_string());
    }
    let inner = text.strip_prefix("${")?.strip_suffix('}')?;
    let mut depth = 0i32;
    for part in inner.chars() {
        depth += i32::from(part == '{') - i32::from(part == '}');
        if depth < 0 {
            return None;
        }
    }
    Some(format!("${{{}}}", inner.split(':').next().unwrap_or(inner)))
}

fn destinations(annotation: &crate::java::bytecode::annotations::Annotation, kind: &Kind) -> Vec<String> {
    if annotations::strings(Some(annotation), "autoStartup")
        .iter()
        .any(|value| value == "false")
    {
        return Vec::new();
    }
    let mut found: Vec<String> = kind
        .elements
        .iter()
        .flat_map(|element| annotations::strings(Some(annotation), element))
        .collect();
    for queue in annotations::nested(Some(annotation), "queuesToDeclare") {
        found.extend(annotations::strings(Some(queue), "value"));
        found.extend(annotations::strings(Some(queue), "name"));
    }
    found.iter().filter_map(|text| destination(text)).collect()
}

/// The destinations the listener annotations of a class or method name.
fn named(annotated: &impl Annotated, kind: &Kind) -> Vec<String> {
    let repeated = annotated
        .annotation(kind.many)
        .map(|all| annotations::nested(Some(all), "value"));
    let all = annotated
        .annotation(kind.one)
        .into_iter()
        .chain(repeated.into_iter().flatten());
    all.flat_map(|annotation| destinations(annotation, kind)).collect()
}

fn listeners(node: &Arc<Loaded>, found: &mut Vec<Listener>) {
    for kind in KINDS {
        let mut add = |destination, method| {
            found.push(Listener {
                broker: kind.broker,
                destination,
                owner: node.clone(),
                method,
            });
        };
        for (at, method) in node.class.methods.iter().enumerate() {
            named(method, kind)
                .into_iter()
                .for_each(|destination| add(destination, Some(at)));
        }
        let handles = |method: &Method| method.annotation(kind.handler).is_some();
        let handlers: Vec<usize> = (0..node.class.methods.len())
            .filter(|at| !kind.handler.is_empty() && handles(&node.class.methods[*at]))
            .collect();
        if handlers.is_empty() {
            continue;
        }
        let only = (handlers.len() == 1).then(|| handlers[0]);
        named(&node.class, kind)
            .into_iter()
            .for_each(|destination| add(destination, only));
    }
}

/// The `@Value` placeholder a field is set to, on itself or on the constructor parameter it is stored from, when
/// nothing else is stored in it.
fn placeholder(program: &Program, field: &Member) -> Option<String> {
    let node = program.index.node(&field.owner)?;
    let declared = node.class.fields.iter().find(|one| one.name == field.name)?;
    let written = |annotation: Option<&crate::java::bytecode::annotations::Annotation>| {
        annotations::strings(annotation, "value").into_iter().next()
    };
    let mut text = written(declared.annotation(VALUE));
    let annotated = text.is_some();
    for at in 0..node.class.methods.len() {
        let method = program.flow(&node, at);
        if !method.analyzed() {
            continue;
        }
        for index in 0..method.len() {
            let store = method.is(index, PUTFIELD) && method.field(index).is_some_and(|put| **put == *field);
            if !store {
                continue;
            }
            if annotated || &*method.def().name != "<init>" {
                return None;
            }
            let position = values::parameter(&method, method.operands(index).last().copied())?;
            let mut found = values::annotations(&method, position);
            let given = written(found.find(|annotation| &*annotation.desc == VALUE))?;
            if text.replace(given.clone()).is_some_and(|other| other != given) {
                return None;
            }
        }
    }
    text.filter(|text| text.starts_with("${"))
        .and_then(|text| destination(&text))
}

/// The one text a value is, as a destination; `None` when a caller may have given it instead.
fn text(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<String> {
    let identity = Origins::new(flow).identity(value);
    if values::may_be_given(flow, &identity) {
        return None;
    }
    let one = |at: &u32| {
        let at = *at as usize;
        match &flow.insn(at)?.operand {
            // A placeholder written where the text is used is not resolved.
            Operand::Ldc(Const::Text(text)) if !text.contains("${") => destination(text),
            Operand::Field(field) if flow.is(at, GETFIELD) || flow.is(at, GETSTATIC) => placeholder(program, field),
            _ => None,
        }
    };
    let mut found = identity.terminals.items().iter().map(one);
    let first = found.next().flatten()?;
    found.all(|other| other.as_deref() == Some(&first)).then_some(first)
}

/// The topic of the `ProducerRecord` the method makes and sends.
fn record(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<String> {
    let origins = Origins::new(flow);
    let made = origins.identity(value).terminals;
    let [object] = made.items() else { return None };
    let is_record = matches!(&flow.insn(*object as usize)?.operand, Operand::Type(desc) if &**desc == RECORD);
    if !is_record || !flow.is(*object as usize, NEW) {
        return None;
    }
    let constructor = (*object as usize + 1..flow.len()).find(|index| {
        let initialises = flow.call(*index).is_some_and(|call| &*call.name == "<init>");
        initialises && origins.identity(flow.receiver(*index)).terminals.items() == [*object]
    })?;
    text(program, flow, flow.argument(constructor, 0))
}

impl Messages {
    pub fn new(program: &Program) -> Messages {
        let mut found = Vec::new();
        for node in program.index.project_classes() {
            listeners(node, &mut found);
        }
        let sets_exchange =
            |call: &Member| &*call.name == "setExchange" && program.index.is_subtype(&call.owner, RABBIT_TEMPLATE);
        let exchange_set = !found.is_empty()
            && program.index.project_classes().iter().any(|node| {
                (0..node.class.methods.len())
                    .map(|at| program.flow(node, at))
                    .any(|method| (0..method.len()).any(|at| method.call(at).is_some_and(|call| sets_exchange(call))))
            });
        Messages {
            listeners: found,
            exchange_set,
        }
    }

    /// The destination a send writes to, when the code shows it.
    fn sent(&self, program: &Program, call: &Call, broker: Broker) -> Option<String> {
        let (flow, at) = (&call.flow, call.index);
        let kinds = descriptor::arguments(&call.target.desc);
        let is = |position: usize, name: &str| kinds.get(position).and_then(|kind| object_name(kind)) == Some(name);
        let string = |position: usize| is(position, "java/lang/String");
        if broker == Broker::Kafka && is(0, RECORD) {
            return record(program, flow, flow.argument(at, 0));
        }
        if !string(0) || kinds.len() < 2 {
            return None;
        }
        let first = || text(program, flow, flow.argument(at, 0));
        if broker != Broker::Rabbit {
            return first();
        }
        if string(1) {
            let exchange = flow.argument(at, 0);
            let identity = Origins::new(flow).identity(exchange);
            let [constant] = identity.terminals.items() else {
                return None;
            };
            let empty = matches!(&flow.insn(*constant as usize)?.operand,
                Operand::Ldc(Const::Text(text)) if text.is_empty());
            return text(program, flow, flow.argument(at, 1)).filter(|_| empty);
        }
        first().filter(|_| !self.exchange_set)
    }

    /// The listeners a send starts, `None` when the call sends nothing that one of them reads.
    pub fn direct(&self, program: &Program, call: &Call, label: &str) -> Option<Sum> {
        let target = &call.target;
        if self.listeners.is_empty() || call.flow.call(call.index).is_none() || !call.flow.analyzed() {
            return None;
        }
        let named = |names: &[&str]| names.contains(&&*target.name);
        let (broker, ..) = *SENDERS
            .iter()
            .find(|(_, kind, names)| named(names) && program.index.is_subtype(&target.owner, kind))?;
        let destination = self.sent(program, call, broker)?;
        let waited = super::handles::holds(program, &call.flow);
        let mut found = Sum::default();
        let receiving = self
            .listeners
            .iter()
            .filter(|listener| listener.broker == broker && listener.destination == destination);
        for listener in receiving {
            let owner = &listener.owner.class.name;
            let method = listener.method.map(|at| listener.owner.method(at));
            let task = method
                .map(|method| program::key(owner, &method.name, &method.desc))
                .unwrap_or_default();
            let start = Start {
                waited,
                ..Start::new("message", destination.clone(), task)
            };
            for (kind, path) in started(vec![start], label).0 {
                if !found.contains(&kind) {
                    let handler = method.map(|method| summaries::label(owner, &method.name, &method.desc));
                    let full = path.iter().cloned().chain(handler).collect();
                    found.0.push((kind, Rc::new(full)));
                }
            }
        }
        (!found.0.is_empty()).then_some(found)
    }
}
