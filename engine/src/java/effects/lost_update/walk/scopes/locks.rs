use super::super::super::values::{Value, names};
use super::super::Walk;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;

const PERSISTENCE: &[&str] = &["jakarta/persistence/", "javax/persistence/", "org/hibernate/"];
const REDIS_CLAIMS: &[&str] = &["setIfAbsent", "setnx", "setNX", "trySet", "putIfAbsent"];
const MANUAL: &[(&str, &str)] = &[
    ("PlatformTransactionManager", "getTransaction"),
    ("TransactionManager", "begin"),
    ("DataSourceTransactionManager", "getTransaction"),
    ("Connection", "setAutoCommit"),
    ("Connection", "setTransactionIsolation"),
    ("EntityTransaction", "begin"),
    ("UserTransaction", "begin"),
    ("Session", "beginTransaction"),
    ("SharedSessionContract", "beginTransaction"),
    ("ClientSession", "startTransaction"),
];

pub fn simple(name: &str) -> &str {
    name.rsplit(['/', '$']).next().unwrap_or(name)
}

pub fn manual_transaction(member: &Member) -> bool {
    MANUAL.iter().any(|(owner, name)| simple(&member.owner) == *owner && &*member.name == *name)
}

impl Walk<'_> {
    pub fn takes_a_lock(&self, member: &Member, arguments: &[Value], fixed: bool) -> bool {
        if &*member.name == "<init>" || self.reads_rows(member) {
            return false;
        }
        if PERSISTENCE.iter().any(|package| member.owner.starts_with(package)) {
            let of_a_query = member.name.starts_with("setLock") || member.name.starts_with("setHint");
            return of_a_query || &*member.name == "buildLockRequest";
        }
        if REDIS_CLAIMS.contains(&&*member.name) {
            return true;
        }
        let of_a_row = arguments
            .first()
            .filter(|_| !fixed)
            .is_some_and(|this| this.ways().iter().any(|way| self.entity_of(way).is_some()));
        let getter = descriptor::argument_count(&member.desc) == 0 && member.name.starts_with("get");
        let by_type = names::lock_type(simple(&member.owner)) && !of_a_row;
        !getter && !of_a_row && names::lock(&member.name) || by_type
    }
}
