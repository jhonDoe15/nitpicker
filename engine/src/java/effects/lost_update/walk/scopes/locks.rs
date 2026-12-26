use super::super::super::values::Value;
use super::super::Walk;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;

const PERSISTENCE: &[&str] = &["jakarta/persistence/", "javax/persistence/", "org/hibernate/"];
const CLAIMS: &[&str] = &["setIfAbsent", "setnx", "setNX", "trySet", "putIfAbsent"];
const CLAIMS_OF_A_FLAG: &[&str] = &["compareAndSet", "weakCompareAndSet", "compareAndExchange"];
const CONDITIONS_OF_REDIS: &[&str] = &["/SetParams;", "/SetArgs;", "$SetOption;"];
const SCRIPTS: &[&str] = &["eval", "evalsha", "evalSha", "fcall"];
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
    MANUAL
        .iter()
        .any(|(owner, name)| &*member.name == *name && simple(&member.owner) == *owner)
}

pub fn claims(member: &Member) -> bool {
    let (owner, name, desc) = (&*member.owner, &*member.name, &*member.desc);
    let of_a_flag = owner.starts_with("java/util/concurrent/atomic/")
        && CLAIMS_OF_A_FLAG.iter().any(|start| name.starts_with(start));
    let of_redis = || {
        let package = owner.to_ascii_lowercase();
        ["redis", "lettuce", "redisson"]
            .iter()
            .any(|library| package.contains(library))
    };
    let conditional = name == "set"
        && (CONDITIONS_OF_REDIS.iter().any(|end| desc.contains(end)) || desc.matches("java/lang/String;").count() > 3);
    let script = SCRIPTS.contains(&name) || desc.contains("/RedisScript;");
    CLAIMS.contains(&name) || of_a_flag || (conditional || script) && of_redis()
}

impl Walk<'_> {
    pub fn takes_a_lock(&self, member: &Member, arguments: &[Value], fixed: bool) -> bool {
        if &*member.name == "<init>" || self.owner(member).reads_rows() {
            return false;
        }
        if PERSISTENCE.iter().any(|package| member.owner.starts_with(package)) {
            let of_a_query = member.name.starts_with("setLock") || member.name.starts_with("setHint");
            return of_a_query || &*member.name == "buildLockRequest";
        }
        if claims(member) {
            return true;
        }
        let of_a_row = arguments
            .first()
            .filter(|_| !fixed)
            .is_some_and(|this| this.ways().iter().any(|way| self.entity_of(way).is_some()));
        let getter = descriptor::argument_count(&member.desc) == 0 && member.name.starts_with("get");
        let by_type = self.owner(member).locks && !of_a_row;
        !getter && !of_a_row && self.world.owners.locks_by_name(&member.name) || by_type
    }
}
