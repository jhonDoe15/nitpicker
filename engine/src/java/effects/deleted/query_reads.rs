//! `deleted/QueryReads.java`: the reads of soft-deleted entities: repository query methods (with their query
//! text, or their derived name) and query strings passed to an `EntityManager`, a Hibernate session or Spring JDBC.
use super::{SoftDelete, simple};
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::ACC_ABSTRACT;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::jdk;
use crate::java::effects::kinds::summaries;
use crate::java::effects::races::repositories::Repositories;
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;

/// `QueryReads.Read`: a declared read has no flow and the repository it is declared on; an inline read has the
/// flow and node of the call.
pub struct Read {
    pub entity: String,
    pub label: String,
    pub text: String,
    pub declaring: Option<String>,
    pub name: String,
    pub desc: String,
    pub at: Option<(Rc<MethodFlow>, usize)>,
}

const QUERY: &str = "Lorg/springframework/data/jpa/repository/Query;";
const MODIFYING: &str = "Lorg/springframework/data/jpa/repository/Modifying;";
const READ_PREFIXES: &[&str] = &["find", "get", "read", "query", "search", "stream", "count", "exists"];
static ROOT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)\b(?:from|join)\s+([A-Za-z_][\w.]*)").expect("pattern"));
const BUILT_IN: &[&str] = &[
    "findById",
    "findAll",
    "getById",
    "getReferenceById",
    "existsById",
    "count",
    "findAllById",
    "getOne",
];
const MANAGERS: &[&str] = &[
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/hibernate/SharedSessionContract",
];
const JDBC: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations",
];

fn word(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// `READ`: `(find|get|read|query|search|stream|count|exists)[A-Z]\w*`, the whole name.
fn read_name(name: &str) -> bool {
    READ_PREFIXES.iter().any(|prefix| {
        let rest = name.strip_prefix(prefix).unwrap_or("");
        name.starts_with(prefix) && rest.starts_with(|first: char| first.is_ascii_uppercase()) && word(rest)
    })
}

/// Java's `String.equalsIgnoreCase`, one character at a time.
fn equals_ignore_case(first: &str, second: &str) -> bool {
    let one = |letter: char, upper: bool| if upper { jdk::upper(letter) } else { jdk::lower(letter) };
    let same = |(left, right): (char, char)| {
        left == right
            || one(left, true) == one(right, true)
            || one(one(left, true), false) == one(one(right, true), false)
    };
    first.chars().count() == second.chars().count() && first.chars().zip(second.chars()).all(same)
}

pub struct QueryReads<'a> {
    program: &'a Program,
    soft: &'a SoftDelete<'a>,
    repositories: Repositories<'a>,
}

impl<'a> QueryReads<'a> {
    pub fn new(program: &'a Program, soft: &'a SoftDelete<'a>) -> QueryReads<'a> {
        QueryReads {
            program,
            soft,
            repositories: Repositories::new(program),
        }
    }

    pub fn declared(&self) -> Vec<Read> {
        let mut reads = Vec::new();
        let index = &self.program.index;
        for node in index.project_classes() {
            let name = &*node.class.name;
            if index.is_external(name) || !index.header(name).is_interface() || !self.program.kinds.is_repository(name)
            {
                continue;
            }
            let entity = self.repositories.entity(name);
            for method in &node.class.methods {
                if method.access & ACC_ABSTRACT != 0 && !BUILT_IN.contains(&&*method.name) {
                    self.declared_read(&mut reads, name, entity.as_deref(), method);
                }
            }
        }
        reads
    }

    fn declared_read(&self, reads: &mut Vec<Read>, owner: &str, entity: Option<&str>, method: &Method) {
        let query = method.annotation(QUERY);
        if method.annotation(MODIFYING).is_some() {
            return;
        }
        let label = summaries::label(owner, &method.name, &method.desc);
        let read = |entity: String, text: String| Read {
            entity,
            label: label.clone(),
            text,
            declaring: Some(owner.to_string()),
            name: method.name.to_string(),
            desc: method.desc.to_string(),
            at: None,
        };
        let texts = annotations::strings(query, "value");
        if let Some(text) = texts.first() {
            reads.extend(self.entities(text).into_iter().map(|found| read(found, text.clone())));
        } else if let (None, Some(entity)) = (query, entity) {
            if read_name(&method.name) {
                reads.push(read(entity.to_string(), method.name.to_string()));
            }
        }
    }

    pub fn inline(&self) -> Vec<Read> {
        let mut reads = Vec::new();
        for flow in self.program.summarised().iter() {
            if flow.external || !flow.analyzed() {
                continue;
            }
            for index in 0..flow.len() {
                let Some(call) = flow.call(index).filter(|call| self.query_call(call)) else {
                    continue;
                };
                let Some(text) = constant(flow, index) else { continue };
                for entity in self.entities(&text) {
                    reads.push(Read {
                        entity,
                        label: summaries::label(&call.owner, &call.name, &call.desc),
                        text: text.clone(),
                        declaring: None,
                        name: call.name.to_string(),
                        desc: call.desc.to_string(),
                        at: Some((flow.clone(), index)),
                    });
                }
            }
        }
        reads
    }

    fn query_call(&self, call: &Member) -> bool {
        let index = &self.program.index;
        let manager = (&*call.name == "createQuery" || &*call.name == "createNativeQuery")
            && index.is_subtype_of_any(&call.owner, MANAGERS);
        let jdbc = call.name.strip_prefix("query").is_some_and(word) && index.is_subtype_of_any(&call.owner, JDBC);
        manager || jdbc
    }

    /// The flagged entities a query text reads from or joins, in the order the flags iterate.
    fn entities(&self, text: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for root in ROOT.captures_iter(text) {
            let root = &root[1];
            let bare = &root[root.rfind('.').map_or(0, |dot| dot + 1)..];
            for (entity, _) in self.soft.flags() {
                let table = self.soft.table(entity);
                let named = equals_ignore_case(bare, &simple(entity))
                    || equals_ignore_case(bare, &table[table.rfind('.').map_or(0, |dot| dot + 1)..]);
                if named && !found.contains(entity) {
                    found.push(entity.clone());
                }
            }
        }
        found
    }
}

fn constant(flow: &MethodFlow, call: usize) -> Option<String> {
    let origins = Origins::new(flow);
    let terminals = origins.identity(flow.argument(call, 0)).terminals;
    terminals
        .items()
        .iter()
        .find_map(|source| match &flow.insn(*source as usize)?.operand {
            Operand::Ldc(Const::Text(text)) => Some(text.to_string()),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::{equals_ignore_case, read_name};

    #[test]
    fn names() {
        assert!(read_name("findByName") && read_name("existsByEmail") && !read_name("findall") && !read_name("save"));
        assert!(equals_ignore_case("ORDERS", "orders") && !equals_ignore_case("order", "orders"));
    }
}
