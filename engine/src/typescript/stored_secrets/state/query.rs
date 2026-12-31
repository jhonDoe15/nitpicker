//! What a query of a database asks for, and where it is written.
use crate::typescript::syntax::{Kind, Node};

pub const OPERATIONS: &[&str] = &[
    "findUnique",
    "findUniqueOrThrow",
    "findFirst",
    "findFirstOrThrow",
    "findMany",
    "create",
    "createManyAndReturn",
    "update",
    "updateManyAndReturn",
    "upsert",
    "delete",
];

/// The columns a query asks for.
#[derive(Default, Clone)]
pub struct Selection {
    /// Only these, when the query names what it wants.
    pub only: Option<Vec<String>>,
    pub omit: Vec<String>,
    /// Hidden columns that the query asks for.
    pub added: Vec<String>,
    pub relations: Vec<(String, Selection)>,
}

impl Selection {
    pub fn takes(&self, column: &str, hidden: bool) -> bool {
        let named = |list: &[String]| list.iter().any(|name| name == column);
        match &self.only {
            Some(only) => named(only),
            None => !named(&self.omit) && (!hidden || named(&self.added)),
        }
    }
}

/// The query and the module it is written in.
#[derive(Clone)]
pub struct Site {
    pub query: String,
    pub module: usize,
}

impl Site {
    pub fn new(query: &str, module: usize) -> Site {
        Site {
            query: query.to_string(),
            module,
        }
    }
}

/// How a query is written, such as `prisma.user.findMany`.
pub fn written(node: &Node) -> String {
    match &node.kind {
        Kind::Name(name) => name.clone(),
        Kind::This => "this".to_string(),
        Kind::Member(object, name) => format!("{}.{name}", written(object)),
        Kind::Call(callee, _) => format!("{}()", written(callee)),
        _ => String::new(),
    }
}
