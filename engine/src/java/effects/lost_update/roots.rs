use super::data::entities::Tables;
use super::judge::settings::Settings;
use super::walk::World;
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{Annotated, enum_value, internal_name};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::races::repositories::Repositories;
use crate::java::spotbugs::words;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const SPRING: &str = "org/springframework/transaction/annotation/Transactional";
const WEAVING: &str = "Lorg/springframework/transaction/annotation/EnableTransactionManagement;";
const ENTRIES: &[&str] = &["Mapping", "GET", "POST", "PUT", "DELETE", "PATCH", "Async", "EventListener"];
const ALONE: &[&str] =
    &["Scheduled", "KafkaListener", "RabbitListener", "JmsListener", "SqsListener", "StreamListener"];
const AT_THE_START: &[&str] = &[
    "org/springframework/boot/ApplicationRunner",
    "org/springframework/boot/CommandLineRunner",
    "org/springframework/beans/factory/InitializingBean",
    "org/springframework/context/SmartLifecycle",
    "org/springframework/context/ApplicationListener",
    "org/flywaydb/core/api/migration/JavaMigration",
    "liquibase/change/custom/CustomTaskChange",
    "org/springframework/batch/core/step/tasklet/Tasklet",
    "org/springframework/batch/item/ItemProcessor",
    "org/springframework/batch/item/ItemWriter",
];
const ONCE: &[&str] = &["PostConstruct", "PreDestroy", "Test", "BeforeEach", "BeforeAll", "ParameterizedTest", "Bean"];
const ONCE_BY_NAME: &[&str] = &[
    "seed",
    "seeder",
    "demo",
    "sample",
    "migration",
    "migrator",
    "fixture",
    "test",
    "tests",
    "initializer",
    "importer",
];
const LEVELS: &[&str] = &["setIsolationLevel", "setIsolationLevelName"];
const POOL_LEVELS: &[&str] = &["setTransactionIsolation", "setDefaultTransactionIsolation", "setConnectionInitSql"];

pub struct Root {
    pub flow: Rc<MethodFlow>,
    pub alone: bool,
}

fn named(flow: &MethodFlow, names: &[&str]) -> bool {
    flow.def().annotations().any(|one| {
        let name = internal_name(&one.desc).rsplit(['/', '$']).next().unwrap_or_default();
        names.iter().any(|end| name == *end || *end == "Mapping" && name.ends_with(end))
    })
}

fn targets(program: &Program, call: &Member) -> Vec<usize> {
    let below = program.index.implementations(&call.owner);
    let classes = std::iter::once(&*call.owner).chain(below.iter().map(|loaded| &*loaded.class.name));
    let found = classes.filter_map(|class| program.declaration(class, &call.name, &call.desc));
    found
        .filter(|(owner, method)| !is_abstract(owner.method(*method)))
        .filter_map(|(owner, method)| program.body(&owner, method))
        .map(|body| body.id)
        .collect()
}

fn called(program: &Program) -> HashSet<usize> {
    let mut found = HashSet::new();
    let mut known = HashMap::new();
    for flow in program.all() {
        let uses = program.lambdas(&flow);
        let references = uses.iter().filter_map(|made| made.reference.clone());
        let calls = (0..flow.len()).filter_map(|index| flow.call(index).cloned());
        for call in calls.chain(references) {
            let name = (call.owner.clone(), call.name.clone(), call.desc.clone());
            let bodies: &Vec<usize> = known.entry(name).or_insert_with(|| targets(program, &call));
            found.extend(bodies.iter().filter(|id| **id != flow.id));
        }
    }
    found
}

fn runs_once(program: &Program, flow: &MethodFlow) -> bool {
    let class: &ClassFile = &flow.owner.class;
    let name = class.name.rsplit('/').next().unwrap_or_default();
    let by_name = words(name).iter().any(|word| ONCE_BY_NAME.contains(&word.as_str()));
    let start = flow.def().desc.contains("ApplicationReadyEvent")
        || flow.def().desc.contains("ContextRefreshedEvent")
        || flow.def().desc.contains("ApplicationStartedEvent");
    let ready = flow.def().annotations().any(|one| {
        let text = format!("{:?}", one.values);
        one.desc.ends_with("/EventListener;")
            && ["ReadyEvent", "StartedEvent", "RefreshedEvent"].iter().any(|end| text.contains(end))
    });
    let listener = &*flow.def().name == "main" || named(flow, ONCE);
    by_name || start || ready || listener || program.index.is_subtype_of_any(&class.name, AT_THE_START)
}

pub fn find(program: &Program, tables: &Tables) -> Vec<Root> {
    let called = called(program);
    let mut found = Vec::new();
    for flow in program.entries() {
        let entry = named(&flow, ENTRIES) || named(&flow, ALONE);
        let made = flow.def().name.starts_with('<') || flow.external || program.imported(&flow);
        if made || !entry && called.contains(&flow.id) || !flow.analyzed() {
            continue;
        }
        if tables.library(flow.owner_name()).is_some() || runs_once(program, &flow) {
            continue;
        }
        let alone = named(&flow, ALONE);
        found.push(Root { flow, alone });
    }
    found
}

fn sets_a_level(flow: &MethodFlow) -> bool {
    let runs = (0..flow.len()).any(|index| {
        flow.call(index)
            .is_some_and(|call| call.owner.ends_with("/TransactionTemplate") && call.name.starts_with("execute"))
    });
    !runs && (0..flow.len()).any(|index| flow.calls_one_of(index, LEVELS))
}

fn builds_a_pool(flow: &MethodFlow) -> bool {
    (0..flow.len()).any(|index| {
        let made = match flow.insn(index).map(|insn| (insn.opcode, &insn.operand)) {
            Some((NEW, Operand::Type(class))) => class.ends_with("DataSource") || class.ends_with("/HikariConfig"),
            _ => false,
        };
        made || flow.calls_one_of(index, POOL_LEVELS)
            || flow.call(index).is_some_and(|call| call.owner.ends_with("/DataSourceBuilder"))
    })
}

pub fn world<'a>(program: &'a Program, roots: &[String]) -> World<'a> {
    let flows = program.all();
    let index = &program.index;
    let mode = |class: &ClassFile| enum_value(class.annotation(WEAVING), "mode") == Some("ASPECTJ");
    let woven = index.project_classes().iter().any(|loaded| mode(&loaded.class));
    World {
        program,
        tables: Tables { index },
        repositories: Repositories::new(program),
        settings: Settings::read(index, roots, flows.iter().any(|flow| builds_a_pool(flow))),
        levels_in_code: flows.iter().any(|flow| sets_a_level(flow)),
        woven: woven || index.library(SPRING).is_none(),
        after: Default::default(),
    }
}
