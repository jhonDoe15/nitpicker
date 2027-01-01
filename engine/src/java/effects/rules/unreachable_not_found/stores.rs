use super::starts_with_one;
use crate::behaviours::{self, Answer};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_BRIDGE;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::program::Program;
use std::sync::Arc;

const REPOSITORY: &str = "org/springframework/data/repository/CrudRepository";
const JPA_REPOSITORY: &str = "org/springframework/data/jpa/repository/JpaRepository";
const DELETE: &str = "deleteById";

struct Store {
    implementation: &'static str,
    behaviour: &'static str,
}

const STORES: [Store; 2] = [
    Store {
        implementation: "org/springframework/data/jpa/repository/support/SimpleJpaRepository",
        behaviour: "spring-data-jpa/delete-by-id-ignores-missing",
    },
    Store {
        implementation: "org/springframework/data/jdbc/repository/support/SimpleJdbcRepository",
        behaviour: "spring-data-jdbc/delete-by-id-ignores-missing",
    },
];

pub const OWN_STORES: &[&str] = &[
    "org/springframework/data/repository/",
    "org/springframework/data/jpa/",
    "org/springframework/data/jdbc/",
];

const OTHER_STORES: &[&str] = &[
    "org/springframework/data/",
    "org/socialsignin/",
    "com/azure/spring/data/",
    "com/google/cloud/spring/data/",
];

fn replaces_delete(program: &Program, class: &Arc<Loaded>, repository: &str) -> bool {
    let index = &program.index;
    let own = class.class.methods.iter().any(|method| {
        let written = method.access & ACC_BRIDGE == 0 && method.code.is_some();
        &*method.name == DELETE && written && descriptor::argument_count(&method.desc) == 1
    });
    let name = &class.class.name;
    own && (STORES.iter().any(|store| index.is_subtype(name, store.implementation))
        || index.is_subtype(repository, name)
        || index
            .ancestors(name)
            .order
            .iter()
            .any(|above| index.is_project(above) && index.is_subtype(repository, above)))
}

fn of_another_store(program: &Program, repository: &str) -> bool {
    let index = &program.index;
    let ancestors = index.ancestors(repository);
    std::iter::once(repository)
        .chain(ancestors.order.iter().map(|above| &**above))
        .any(|one| {
            let is_other = starts_with_one(one, OTHER_STORES) && !starts_with_one(one, OWN_STORES);
            is_other && index.is_subtype(one, REPOSITORY)
        })
}

pub struct Silent {
    pub jpa: bool,
    pub any: bool,
}

impl Silent {
    pub fn of(program: &Program) -> Silent {
        let answers = STORES.map(|store| {
            let manifest = program.index.manifest(store.implementation)?;
            Some(behaviours::by_manifest(store.behaviour, &manifest) == Answer::Holds)
        });
        let mut present = answers.iter().flatten().peekable();
        Silent {
            jpa: answers[0] == Some(true),
            any: present.peek().is_some() && present.all(|holds| *holds),
        }
    }
}

pub fn is_delete(program: &Program, silent: &Silent, call: &Member) -> bool {
    let index = &program.index;
    let holds = || {
        if index.is_subtype(&call.owner, JPA_REPOSITORY) {
            silent.jpa
        } else {
            silent.any
        }
    };
    &*call.name == DELETE
        && descriptor::argument_count(&call.desc) == 1
        && descriptor::returns(&call.desc) == "V"
        && index.is_subtype(&call.owner, REPOSITORY)
        && !of_another_store(program, &call.owner)
        && holds()
        && !index
            .project_classes()
            .iter()
            .any(|class| replaces_delete(program, class, &call.owner))
}
