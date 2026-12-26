use super::super::annotated::simple;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;

const ENTRIES: &[&str] = &["GET", "POST", "PUT", "DELETE", "PATCH", "Async", "EventListener"];
const ALONE: &[&str] = &[
    "Scheduled",
    "Schedules",
    "KafkaListener",
    "KafkaListeners",
    "KafkaHandler",
    "RabbitListener",
    "RabbitListeners",
    "RabbitHandler",
    "JmsListener",
    "JmsListeners",
    "SqsListener",
    "SqsHandler",
    "StreamListener",
    "PulsarListener",
    "ServiceActivator",
    "Incoming",
    "XxlJob",
];
const ALONE_BY_TYPE: &[&str] = &[
    "java/lang/Runnable",
    "java/util/TimerTask",
    "org/quartz/Job",
    "org/springframework/scheduling/quartz/QuartzJobBean",
    "com/xxl/job/core/handler/IJobHandler",
    "org/springframework/amqp/core/MessageListener",
    "org/springframework/amqp/rabbit/listener/api/ChannelAwareMessageListener",
    "org/springframework/kafka/listener/GenericMessageListener",
    "org/springframework/kafka/listener/MessageListener",
    "org/springframework/data/redis/connection/MessageListener",
    "org/apache/rocketmq/spring/core/RocketMQListener",
    "jakarta/jms/MessageListener",
    "javax/jms/MessageListener",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Request,
    Alone,
    InsideThePublisher,
}

pub fn has(carried: &[String], names: &[&str]) -> bool {
    carried.iter().any(|one| names.contains(&simple(one)))
}

pub fn is_entry(carried: &[String]) -> bool {
    has(carried, ENTRIES) || has(carried, ALONE) || carried.iter().any(|one| one.ends_with("Mapping"))
}

fn made_here(program: &Program, class: &str) -> bool {
    let made = |flow: &MethodFlow, index: usize| {
        let insn = flow.insn(index).map(|insn| (insn.opcode, &insn.operand));
        matches!(insn, Some((NEW, Operand::Type(made))) if **made == *class)
    };
    program
        .all()
        .iter()
        .any(|flow| (0..flow.len()).any(|index| made(flow, index)))
}

fn published_here(program: &Program, flow: &MethodFlow) -> bool {
    let kinds = descriptor::arguments(&flow.def().desc);
    let Some(event) = kinds.first().and_then(|kind| descriptor::object_name(kind)) else {
        return true;
    };
    let index = &program.index;
    let own = index.is_project(event) || index.is_external(event) || event.starts_with("java/");
    own || made_here(program, event)
}

pub fn kind(program: &Program, flow: &MethodFlow, carried: &[String], of_the_class: &[String]) -> Kind {
    if has(carried, ALONE) || program.index.is_subtype_of_any(flow.owner_name(), ALONE_BY_TYPE) {
        return Kind::Alone;
    }
    let apart = has(carried, &["Async"]) || has(of_the_class, &["Async"]);
    if has(carried, &["EventListener"]) && !apart && published_here(program, flow) {
        return Kind::InsideThePublisher;
    }
    Kind::Request
}
