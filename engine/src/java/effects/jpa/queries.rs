//! `jpa/Queries.java`: where the rows a call returns come from (a repository query method or a JPA query) and
//! which relations that query fetches with them.
use super::entities::Entities;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use regex::Regex;
use std::sync::LazyLock;

/// `Queries.Origin`: the label of the query and the relations it fetches.
#[derive(Debug, Clone)]
pub struct Origin {
    pub label: String,
    pub fetched: Vec<String>,
}

const QUERY_PREFIXES: &[&str] = &["find", "read", "get", "query", "search", "stream"];
static JOIN_FETCH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)\bjoin\s+fetch\s+\w+\.(\w+)").expect("pattern"));
const RESULTS: &[&str] = &["java/lang/Iterable", "java/util/stream/BaseStream"];
const JPA_QUERIES: &[&str] = &["jakarta/persistence/Query", "javax/persistence/Query"];
const MANAGERS: &[&str] = &["jakarta/persistence/EntityManager", "javax/persistence/EntityManager"];
const QUERY_STEPS: &[&str] = &[
    "setParameter",
    "setMaxResults",
    "setFirstResult",
    "setFlushMode",
    "setLockMode",
    "setTimeout",
    "setCacheable",
    "setReadOnly",
];
const ENTITY_GRAPH: &str = "Lorg/springframework/data/jpa/repository/EntityGraph;";
const QUERY: &str = "Lorg/springframework/data/jpa/repository/Query;";

/// `QUERY_METHOD`: `(find|read|get|query|search|stream)[A-Z]?\w*`, the whole name.
fn query_method(name: &str) -> bool {
    let word = |rest: &str| rest.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    QUERY_PREFIXES
        .iter()
        .any(|prefix| name.strip_prefix(prefix).is_some_and(word))
}

fn add(fetched: &mut Vec<String>, name: String) {
    if !fetched.contains(&name) {
        fetched.push(name);
    }
}

fn join_fetched(text: &str) -> Vec<String> {
    let mut fetched = Vec::new();
    for found in JOIN_FETCH.captures_iter(text) {
        add(&mut fetched, found[1].to_string());
    }
    fetched
}

fn constant(flow: &MethodFlow, origins: &Origins, call: usize) -> Option<String> {
    let terminals = origins.identity(flow.argument(call, 0)).terminals;
    terminals
        .items()
        .iter()
        .find_map(|source| match &flow.insn(*source as usize)?.operand {
            Operand::Ldc(Const::Text(text)) => Some(text.to_string()),
            _ => None,
        })
}

pub struct Queries<'a> {
    program: &'a Program,
    entities: &'a Entities<'a>,
}

impl<'a> Queries<'a> {
    pub fn new(program: &'a Program, entities: &'a Entities<'a>) -> Queries<'a> {
        Queries { program, entities }
    }

    pub fn origin(&self, flow: &MethodFlow, index: usize) -> Option<Origin> {
        let call = flow.call(index)?;
        let index_of = &self.program.index;
        let result = descriptor::returns(&call.desc).strip_prefix('L')?.strip_suffix(';')?;
        if !index_of.is_subtype_of_any(result, RESULTS) {
            return None;
        }
        if self.program.kinds.is_repository(&call.owner) && query_method(&call.name) {
            let label = summaries::label(&call.owner, &call.name, &call.desc);
            return Some(Origin {
                label,
                fetched: self.repository_plan(call),
            });
        }
        let results = &*call.name == "getResultList" || &*call.name == "getResultStream";
        if results && index_of.is_subtype_of_any(&call.owner, JPA_QUERIES) {
            return self.jpql(flow, index, call, 0);
        }
        None
    }

    fn repository_plan(&self, call: &Member) -> Vec<String> {
        let mut fetched = Vec::new();
        let index = &self.program.index;
        let ancestors = index.ancestors(&call.owner);
        let arguments = &call.desc[..call.desc.find(')').map_or(0, |close| close + 1)];
        for kind in std::iter::once(&*call.owner).chain(ancestors.order.iter().map(|name| &**name)) {
            let Some(node) = index.node(kind).filter(|_| index.is_project(kind)) else {
                continue;
            };
            for method in &node.class.methods {
                if method.name == call.name && method.desc.starts_with(arguments) {
                    self.plan(method, &mut fetched);
                }
            }
        }
        fetched
    }

    fn plan(&self, method: &crate::java::bytecode::class::Method, fetched: &mut Vec<String>) {
        let graph = method.annotation(ENTITY_GRAPH);
        for path in annotations::strings(graph, "attributePaths") {
            add(fetched, path.split('.').next().unwrap_or("").to_string());
        }
        for name in annotations::strings(graph, "value") {
            self.entities
                .graph(&name)
                .iter()
                .for_each(|node| add(fetched, node.clone()));
        }
        for text in annotations::strings(method.annotation(QUERY), "value") {
            for name in join_fetched(&text) {
                add(fetched, name);
            }
        }
    }

    fn jpql(&self, flow: &MethodFlow, index: usize, results: &Member, depth: usize) -> Option<Origin> {
        if depth > 12 || !flow.analyzed() {
            return None;
        }
        let origins = Origins::new(flow);
        let index_of = &self.program.index;
        for source in origins.identity(flow.receiver(index)).terminals.items() {
            let source = *source as usize;
            let Some(call) = flow.call(source) else { continue };
            if QUERY_STEPS.contains(&&*call.name) && index_of.is_subtype_of_any(&call.owner, JPA_QUERIES) {
                return self.jpql(flow, source, results, depth + 1);
            }
            if !index_of.is_subtype_of_any(&call.owner, MANAGERS) {
                continue;
            }
            let text = constant(flow, &origins, source);
            let label = || summaries::label(&results.owner, &results.name, &results.desc);
            match (&*call.name, &text) {
                ("createQuery", Some(text)) => {
                    return Some(Origin {
                        label: label(),
                        fetched: join_fetched(text),
                    });
                }
                ("createNamedQuery", Some(text)) => {
                    if let Some(query) = self.entities.named_query(text) {
                        return Some(Origin {
                            label: label(),
                            fetched: join_fetched(query),
                        });
                    }
                }
                ("createNativeQuery", _) => {
                    return Some(Origin {
                        label: label(),
                        fetched: Vec::new(),
                    });
                }
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{join_fetched, query_method};

    #[test]
    fn query_methods_and_fetches() {
        assert!(query_method("findAllByName") && query_method("get") && query_method("stream_x"));
        assert!(!query_method("save") && !query_method("find$x") && !query_method("finé"));
        let text = "select o from Order o JOIN  FETCH o.items left join fetch o.owner join fetch o.items";
        assert_eq!(join_fetched(text), ["items", "owner"]);
    }
}
