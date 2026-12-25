//! `races/Repositories.java`: the Spring Data repository a call goes to, the entity it keeps, and whether a query
//! method locks the rows it reads or the entity has a version.
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use regex::Regex;
use std::sync::{Arc, LazyLock};

const LOCK: &str = "Lorg/springframework/data/jpa/repository/Lock;";
const QUERY: &str = "Lorg/springframework/data/jpa/repository/Query;";
const VERSION: &[&str] = &[
    "Ljakarta/persistence/Version;",
    "Ljavax/persistence/Version;",
    "Lorg/springframework/data/annotation/Version;",
];
static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new("Repository<L([^;<]+)[;<]").expect("pattern"));
static FOR_UPDATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)for(?-u:\s)+(update|share)(?-u:\b)").expect("pattern"));

pub struct Repositories<'a> {
    program: &'a Program,
}

fn type_of<'f>(flow: &'f MethodFlow, at: usize) -> Option<&'f str> {
    match &flow.insn(at)?.operand {
        Operand::Field(field) => object_name(&field.desc),
        Operand::Method(call) => object_name(descriptor::returns(&call.desc)),
        _ => None,
    }
}

fn locked_method(method: &Method) -> bool {
    if method.annotation(LOCK).is_some() {
        return true;
    }
    let texts = annotations::strings(method.annotation(QUERY), "value");
    texts.iter().any(|text| FOR_UPDATE.is_match(&text.to_ascii_lowercase()))
}

impl<'a> Repositories<'a> {
    pub fn new(program: &'a Program) -> Repositories<'a> {
        Repositories { program }
    }

    /// The repository type a call goes to: its owner, or for a static call (a Kotlin extension) the type of its
    /// first argument.
    pub fn receiver(&self, flow: &MethodFlow, index: usize) -> Option<String> {
        let call = flow.call(index)?;
        let kinds = &self.program.kinds;
        if !flow.is(index, INVOKESTATIC) {
            return kinds.is_repository(&call.owner).then(|| call.owner.to_string());
        }
        descriptor::arguments(&call.desc)
            .first()
            .and_then(|first| object_name(first))?;
        let identity = Origins::new(flow).identity(flow.argument(index, 0));
        for terminal in identity.terminals.items() {
            if let Some(kind) = type_of(flow, *terminal as usize).filter(|kind| kinds.is_repository(kind)) {
                return Some(kind.to_string());
            }
        }
        for (position, parameter) in descriptor::arguments(&flow.def().desc).iter().enumerate() {
            let named = object_name(parameter).filter(|kind| kinds.is_repository(kind));
            if let Some(kind) = named.filter(|_| identity.parameters.contains(flow.parameter_slot(position))) {
                return Some(kind.to_string());
            }
        }
        None
    }

    pub fn same(&self, left: &str, right: &str) -> bool {
        self.program.index.is_subtype(left, right) || self.program.index.is_subtype(right, left)
    }

    fn with_ancestors(&self, kind: &str) -> Vec<Arc<str>> {
        let ancestors = self.program.index.ancestors(kind);
        std::iter::once(Arc::from(kind))
            .chain(ancestors.order.iter().cloned())
            .collect()
    }

    /// The entity type of a repository, from the generic signature of the first type that names one.
    pub fn entity(&self, repository: &str) -> Option<String> {
        for kind in self.with_ancestors(repository) {
            let signature = self
                .program
                .index
                .node(&kind)
                .and_then(|node| node.class.signature.clone());
            if let Some(found) = signature.as_deref().and_then(|text| ENTITY.captures(text)) {
                return Some(found[1].to_string());
            }
        }
        None
    }

    pub fn versioned(&self, entity: Option<&str>) -> bool {
        let Some(entity) = entity else { return false };
        for kind in self.with_ancestors(entity) {
            let Some(node) = self.program.index.node(&kind) else {
                continue;
            };
            let class = &node.class;
            let fields = class.fields.iter().any(|field| field.any_annotation(VERSION).is_some());
            if fields
                || class
                    .methods
                    .iter()
                    .any(|method| method.any_annotation(VERSION).is_some())
            {
                return true;
            }
        }
        false
    }

    /// Whether the repository's query method locks the rows it reads.
    pub fn locked(&self, call: &Member, repository: &str) -> bool {
        let arguments = descriptor::parameters(&call.desc);
        for kind in self.with_ancestors(repository) {
            let Some(node) = self.program.index.node(&kind) else {
                continue;
            };
            let same = |method: &&Method| method.name == call.name && method.desc.starts_with(arguments);
            if node.class.methods.iter().filter(same).any(locked_method) {
                return true;
            }
        }
        false
    }
}
