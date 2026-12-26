use super::super::values::names;
use super::scopes::locks::simple;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::ClassIndex;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::sync::Arc;

const REPOSITORY: &str = "org/springframework/data/repository/Repository";
const MANAGERS: &[&str] = &[
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/hibernate/Session",
    "org/hibernate/SharedSessionContract",
];
const JDBC: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/JdbcTemplate",
];
const UNSEEN_JDBC: &[&str] = &[
    "org/springframework/jdbc/core/namedparam/",
    "org/springframework/jdbc/core/simple/",
];
const CONNECTION: &str = "java/sql/Connection";
const DOCUMENTS: &[&str] = &[
    "org/springframework/data/mongodb/core/MongoOperations",
    "org/springframework/data/mongodb/core/MongoTemplate",
];
const MAPPERS: &[&str] = &[
    "com/baomidou/mybatisplus/core/mapper/BaseMapper",
    "com/baomidou/mybatisplus/extension/service/IService",
];
const MAPPER: &str = "Lorg/apache/ibatis/annotations/Mapper;";
const STATEMENTS: &[&str] = &[
    "Lorg/apache/ibatis/annotations/Select;",
    "Lorg/apache/ibatis/annotations/Update;",
];
const OPERATIONS: &str = "org/springframework/transaction/support/TransactionOperations";
const TEMPLATE: &str = "org/springframework/transaction/support/TransactionTemplate";
const DEFINITION: &str = "org/springframework/transaction/support/DefaultTransactionDefinition";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    Repository,
    Manager,
    Jdbc,
    UnseenJdbc,
    Documents,
    Mapper,
    None,
}

#[derive(Debug, Clone, Copy)]
pub struct Owner {
    pub data: Data,
    pub locks: bool,
    pub defines: bool,
    pub runs: bool,
}

impl Owner {
    pub fn reads_or_stores(self) -> bool {
        !matches!(self.data, Data::None | Data::UnseenJdbc)
    }

    pub fn reads_rows(self) -> bool {
        matches!(self.data, Data::Repository | Data::Mapper)
    }
}

#[derive(Default)]
pub struct Owners {
    known: RefCell<FxHashMap<Arc<str>, Owner>>,
    locks: RefCell<FxHashMap<Arc<str>, bool>>,
}

fn has_statements(index: &ClassIndex, class: &str) -> bool {
    let header = index.header(class);
    let of_a_method = |class: &crate::java::bytecode::class::ClassFile| {
        class
            .methods
            .iter()
            .any(|method| method.any_annotation(STATEMENTS).is_some())
    };
    header.is_interface() && header.class().is_some_and(of_a_method)
}

fn data(index: &ClassIndex, owner: &str) -> Data {
    let is = |kinds: &[&str]| index.is_subtype_of_any(owner, kinds);
    if is(&[REPOSITORY]) {
        Data::Repository
    } else if is(MANAGERS) {
        Data::Manager
    } else if is(JDBC) {
        Data::Jdbc
    } else if owner == CONNECTION || UNSEEN_JDBC.iter().any(|package| owner.starts_with(package)) {
        Data::UnseenJdbc
    } else if is(DOCUMENTS) {
        Data::Documents
    } else if is(MAPPERS) || index.annotated(owner, MAPPER) || has_statements(index, owner) {
        Data::Mapper
    } else {
        Data::None
    }
}

impl Owners {
    pub fn of(&self, index: &ClassIndex, owner: &Arc<str>) -> Owner {
        if let Some(known) = self.known.borrow().get(owner) {
            return *known;
        }
        let found = Owner {
            data: data(index, owner),
            locks: names::lock_type(simple(owner)),
            defines: index.is_subtype_of_any(owner, &[TEMPLATE, DEFINITION]),
            runs: index.is_subtype_of_any(owner, &[OPERATIONS, TEMPLATE]),
        };
        self.known.borrow_mut().insert(owner.clone(), found);
        found
    }

    pub fn locks_by_name(&self, method: &Arc<str>) -> bool {
        if let Some(known) = self.locks.borrow().get(method) {
            return *known;
        }
        let found = names::lock(method);
        self.locks.borrow_mut().insert(method.clone(), found);
        found
    }
}
