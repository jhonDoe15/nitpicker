mod kinds;
mod reach;

use super::annotated::carried;
use super::data::entities::Tables;
use super::judge::settings::Settings;
use super::walk::World;
use super::walk::scopes::aspects::Guards;
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::effects::classes::annotations::{Annotated, enum_value};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::races::repositories::Repositories;
use crate::java::spotbugs::words;
pub use kinds::Kind;
use kinds::{has, is_entry, kind};
use reach::{Calls, Reached};
use std::rc::Rc;

const SPRING: &str = "org/springframework/transaction/annotation/Transactional";
const WEAVING: &str = "Lorg/springframework/transaction/annotation/EnableTransactionManagement;";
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
const ONCE: &[&str] = &[
    "PostConstruct",
    "PreDestroy",
    "Test",
    "BeforeEach",
    "BeforeAll",
    "ParameterizedTest",
    "Bean",
];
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
const POOL_LEVELS: &[&str] = &[
    "setTransactionIsolation",
    "setDefaultTransactionIsolation",
    "setConnectionInitSql",
];

pub struct Root {
    pub flow: Rc<MethodFlow>,
    pub kind: Kind,
    pub reached: Reached,
}

fn runs_once(program: &Program, flow: &MethodFlow, carried: &[String]) -> bool {
    let class: &ClassFile = &flow.owner.class;
    let name = class.name.rsplit('/').next().unwrap_or_default();
    let by_name = words(name).iter().any(|word| ONCE_BY_NAME.contains(&word.as_str()));
    let start = flow.def().desc.contains("ApplicationReadyEvent")
        || flow.def().desc.contains("ContextRefreshedEvent")
        || flow.def().desc.contains("ApplicationStartedEvent");
    let ready = flow.def().annotations().any(|one| {
        let text = format!("{:?}", one.values);
        one.desc.ends_with("/EventListener;")
            && ["ReadyEvent", "StartedEvent", "RefreshedEvent"]
                .iter()
                .any(|end| text.contains(end))
    });
    let listener = &*flow.def().name == "main" || has(carried, ONCE);
    by_name || start || ready || listener || program.index.is_subtype_of_any(&class.name, AT_THE_START)
}

pub fn find(world: &World) -> Vec<Root> {
    let (program, tables) = (world.program, &world.tables);
    let calls = Calls::of(program, &world.owners);
    let mut found = Vec::new();
    for flow in program.entries().iter() {
        let own = carried(&program.index, flow.def().annotations());
        let made = flow.def().name.starts_with('<') || flow.external || program.imported(flow);
        if made || !is_entry(&own) && calls.called.contains(&flow.id) || !flow.analyzed() {
            continue;
        }
        if tables.library(flow.owner_name()).is_some() || runs_once(program, flow, &own) {
            continue;
        }
        let of_the_class = carried(&program.index, flow.owner.class.annotations());
        let kind = kind(program, flow, &own, &of_the_class);
        let reached = calls.reached(flow.id);
        found.push(Root {
            flow: flow.clone(),
            kind,
            reached,
        });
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
            || flow
                .call(index)
                .is_some_and(|call| call.owner.ends_with("/DataSourceBuilder"))
    })
}

pub fn world<'a>(program: &'a Program, roots: &[String]) -> World<'a> {
    let flows = program.all();
    let index = &program.index;
    let mode = |class: &ClassFile| enum_value(class.annotation(WEAVING), "mode") == Some("ASPECTJ");
    let woven = index.project_classes().iter().any(|loaded| mode(&loaded.class));
    World {
        program,
        tables: Tables {
            index,
            ids: Default::default(),
            lineages: Default::default(),
        },
        repositories: Repositories::new(program),
        settings: Settings::read(index, roots, flows.iter().any(|flow| builds_a_pool(flow))),
        levels_in_code: flows.iter().any(|flow| sets_a_level(flow)),
        guards: Guards::of(program),
        owners: Default::default(),
        woven: woven || index.library(SPRING).is_none(),
        after: Default::default(),
        targets: Default::default(),
    }
}
