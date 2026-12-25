//! The executor beans the module declares, and which of them Spring would hand to a place that asks by name.
use super::{Pool, Size, sizes};
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::ARETURN;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use std::collections::HashMap;
use std::sync::Arc;

const EXECUTOR: &str = "java/util/concurrent/Executor";
const BEAN: &str = "Lorg/springframework/context/annotation/Bean;";
const PRIMARY: &str = "Lorg/springframework/context/annotation/Primary;";
const QUALIFIERS: &[&str] = &[
    "Lorg/springframework/beans/factory/annotation/Qualifier;",
    "Ljakarta/inject/Named;",
    "Ljavax/inject/Named;",
];
const RESOURCES: &[&str] = &["Ljakarta/annotation/Resource;", "Ljavax/annotation/Resource;"];

#[derive(Clone)]
struct Bean {
    /// The name it is known by, whichever of its names asks.
    name: String,
    /// A profile or condition decides whether it exists.
    conditional: bool,
    primary: bool,
    size: Size,
}

impl Bean {
    fn pool(&self) -> Pool {
        let size = if self.conditional { Size::Unknown } else { self.size };
        Pool::new(format!("bean:{}", self.name), size)
    }
}

#[derive(Default)]
pub(super) struct Beans {
    named: HashMap<String, Vec<Bean>>,
    /// The bean each `@Bean` method makes, by method key.
    makers: HashMap<String, Bean>,
}

fn first_name(found: &[&Annotation], element: &str) -> Option<String> {
    let names = found
        .iter()
        .flat_map(|annotation| annotations::strings(Some(annotation), element));
    names.into_iter().find(|name| !name.is_empty())
}

/// The name a `@Qualifier` or `@Resource` among the annotations asks for.
pub(super) fn qualified<'a>(found: impl Iterator<Item = &'a Annotation>) -> Option<String> {
    let all: Vec<_> = found.collect();
    let of = |kinds: &[&str]| {
        all.iter()
            .copied()
            .filter(|a| kinds.contains(&&*a.desc))
            .collect::<Vec<_>>()
    };
    first_name(&of(QUALIFIERS), "value").or_else(|| first_name(&of(RESOURCES), "name"))
}

fn conditional(annotated: &impl Annotated) -> bool {
    let decides = |desc: &str| desc.contains("Profile") || desc.contains("Condition");
    annotated.annotations().any(|annotation| decides(&annotation.desc))
}

/// The size of what a `@Bean` method returns, when every return gives the same.
fn returned(program: &Program, node: &Arc<Loaded>, at: usize) -> Size {
    let flow = program.flow(node, at);
    if !flow.analyzed() {
        return Size::Unknown;
    }
    let origins = Origins::new(&flow);
    let mut sizes = Vec::new();
    for index in (0..flow.len()).filter(|index| flow.is(*index, ARETURN)) {
        let identity = origins.identity(flow.operands(index).first().copied());
        if identity.terminals.is_empty() || crate::java::effects::starts::values::may_be_given(&flow, &identity) {
            return Size::Unknown;
        }
        let made = identity
            .terminals
            .items()
            .iter()
            .map(|at| sizes::made(&flow, *at as usize).unwrap_or_default());
        sizes.extend(made);
    }
    let first = sizes.first().copied().unwrap_or_default();
    if sizes.iter().all(|size| *size == first) {
        first
    } else {
        Size::Unknown
    }
}

impl Beans {
    pub(super) fn add(&mut self, program: &Program, node: &Arc<Loaded>, at: usize, method: &Method) {
        let Some(annotation) = method.annotation(BEAN) else {
            return;
        };
        let returns = object_name(descriptor::returns(&method.desc));
        if !returns.is_some_and(|kind| program.index.is_subtype(kind, EXECUTOR)) {
            return;
        }
        let mut names = annotations::strings(Some(annotation), "name");
        names.extend(annotations::strings(Some(annotation), "value"));
        names.retain(|name| !name.is_empty());
        if names.is_empty() {
            names.push(method.name.to_string());
        }
        let bean = Bean {
            name: names[0].clone(),
            conditional: conditional(method) || conditional(&node.class),
            primary: method.annotation(PRIMARY).is_some(),
            size: returned(program, node, at),
        };
        self.makers
            .insert(program::key(&node.class.name, &method.name, &method.desc), bean.clone());
        names.extend(qualified(method.annotations()));
        names.dedup();
        for name in names {
            self.named.entry(name).or_default().push(bean.clone());
        }
    }

    /// The bean a qualifier asks for: no size when several answer to it.
    pub(super) fn qualified(&self, name: &str) -> Option<Pool> {
        match self.named.get(name)?.as_slice() {
            [one] => Some(one.pool()),
            _ => Some(Pool::new(format!("bean:{name}"), Size::Unknown)),
        }
    }

    /// The bean a field or parameter of that name is given: none when a primary bean takes its place.
    pub(super) fn injected(&self, name: &str) -> Option<Pool> {
        let found = self.named.get(name)?;
        let outranked = self
            .all()
            .any(|bean| bean.primary && found.iter().all(|one| one.name != bean.name));
        (!outranked).then(|| self.qualified(name)).flatten()
    }

    /// Spring picks an unnamed `@Async`'s executor by type before the name `taskExecutor`, so the name decides only
    /// when no other executor bean is declared.
    pub(super) fn default_async(&self) -> Option<Pool> {
        let alone = self.all().all(|bean| bean.name == "taskExecutor");
        alone.then(|| self.qualified("taskExecutor")).flatten()
    }

    fn all(&self) -> impl Iterator<Item = &Bean> {
        self.named.values().flatten()
    }

    pub(super) fn made_by(&self, owner: &str, name: &str, desc: &str) -> Option<Pool> {
        self.makers.get(&program::key(owner, name, desc)).map(Bean::pool)
    }
}
