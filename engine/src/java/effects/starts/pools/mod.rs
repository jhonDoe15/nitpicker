//! Which pool runs a piece of work and how many threads it has: the field or bean the code reads it by, so that two
//! starts can be told to share it, and its size where the code shows it.
mod sizes;

use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ARETURN, GETFIELD, GETSTATIC, PUTFIELD, PUTSTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use std::collections::HashMap;
use std::sync::Arc;

const EXECUTOR: &str = "java/util/concurrent/Executor";
const BEAN: &str = "Lorg/springframework/context/annotation/Bean;";
const QUALIFIERS: &[&str] =
    &["Lorg/springframework/beans/factory/annotation/Qualifier;", "Ljakarta/inject/Named;", "Ljavax/inject/Named;"];
const RESOURCES: &[&str] = &["Ljakarta/annotation/Resource;", "Ljavax/annotation/Resource;"];
const ASYNC_CONFIGURER: &str = "org/springframework/scheduling/annotation/AsyncConfigurer";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Size {
    #[default]
    Unknown,
    /// No work waits behind a busy thread.
    Open,
    /// This many run at once while further work waits.
    Threads(u32),
    /// The work runs in the caller.
    Inline,
}

impl Size {
    pub fn text(self) -> String {
        match self {
            Size::Unknown => String::new(),
            Size::Open => "open".to_string(),
            Size::Threads(count) => count.to_string(),
            Size::Inline => "inline".to_string(),
        }
    }

    pub fn parse(text: &str) -> Size {
        match text {
            "open" => Size::Open,
            "inline" => Size::Inline,
            _ => text.parse().map_or(Size::Unknown, Size::Threads),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pool {
    /// `field:p/Type.name`, `bean:name`, `common`, `default`, or empty when the code does not show which.
    pub id: String,
    pub size: Size,
}

impl Pool {
    fn new(id: String, size: Size) -> Pool {
        Pool { id, size }
    }
}

struct Bean {
    /// A profile or condition decides whether it exists.
    conditional: bool,
    size: Size,
}

/// The executor beans of the module's own classes.
#[derive(Default)]
pub struct Pools {
    beans: HashMap<String, Vec<Bean>>,
    /// The bean each `@Bean` method makes, by method key.
    makers: HashMap<String, String>,
    configured: bool,
}

fn conditional(annotated: &impl Annotated) -> bool {
    let decides = |desc: &str| desc.contains("Profile") || desc.contains("Condition");
    annotated.annotations().any(|annotation| decides(&annotation.desc))
}

fn first_name(annotated: &[&crate::java::bytecode::annotations::Annotation], element: &str) -> Option<String> {
    let names = annotated.iter().flat_map(|annotation| annotations::strings(Some(annotation), element));
    names.into_iter().find(|name| !name.is_empty())
}

/// The name a `@Qualifier` or `@Resource` among the annotations asks for.
fn qualified<'a>(found: impl Iterator<Item = &'a crate::java::bytecode::annotations::Annotation>) -> Option<String> {
    let all: Vec<_> = found.collect();
    let of = |kinds: &[&str]| all.iter().copied().filter(|a| kinds.contains(&&*a.desc)).collect::<Vec<_>>();
    first_name(&of(QUALIFIERS), "value").or_else(|| first_name(&of(RESOURCES), "name"))
}

/// The size of what a `@Bean` method returns, when every return gives the same.
fn returned(program: &Program, node: &Arc<Loaded>, at: usize) -> Size {
    let flow = program.flow(node, at);
    if !flow.analyzed() {
        return Size::Unknown;
    }
    let origins = Origins::new(&flow);
    let returns = (0..flow.len()).filter(|index| flow.is(*index, ARETURN));
    let terminals =
        returns.flat_map(|index| origins.identity(flow.operands(index).first().copied()).terminals.items().to_vec());
    let mut sizes = terminals.map(|at| sizes::made(&flow, at as usize).unwrap_or_default());
    let first = sizes.next().unwrap_or_default();
    if sizes.all(|size| size == first) { first } else { Size::Unknown }
}

impl Pools {
    pub fn new(program: &Program) -> Pools {
        let mut pools = Pools::default();
        for node in program.index.project_classes() {
            pools.configured |= program.index.is_subtype(&node.class.name, ASYNC_CONFIGURER);
            for (at, method) in node.class.methods.iter().enumerate() {
                pools.add(program, node, at, method);
            }
        }
        pools
    }

    fn add(&mut self, program: &Program, node: &Arc<Loaded>, at: usize, method: &Method) {
        let Some(annotation) = method.annotation(BEAN) else {
            return;
        };
        let returns = sizes::named_class(descriptor::returns(&method.desc));
        if !returns.is_some_and(|kind| program.index.is_subtype(kind, EXECUTOR)) {
            return;
        }
        let mut names = annotations::strings(Some(annotation), "name");
        names.extend(annotations::strings(Some(annotation), "value"));
        names.retain(|name| !name.is_empty());
        if names.is_empty() {
            names.push(method.name.to_string());
        }
        self.makers.insert(program::key(&node.class.name, &method.name, &method.desc), names[0].clone());
        names.extend(qualified(method.annotations()));
        let conditional = conditional(method) || conditional(&node.class);
        let size = returned(program, node, at);
        for name in names {
            self.beans.entry(name).or_default().push(Bean { conditional, size });
        }
    }

    fn bean(&self, name: &str) -> Option<Pool> {
        let defined = self.beans.get(name)?;
        let size = match defined.as_slice() {
            [one] if !one.conditional => one.size,
            _ => Size::Unknown,
        };
        Some(Pool::new(format!("bean:{name}"), size))
    }

    /// The pool an `@Async` method runs on, by the qualifier it names (`default` when it names none).
    pub fn asynchronous(&self, qualifier: &str) -> Pool {
        if qualifier != "default" {
            let unknown = || Pool::new(format!("bean:{qualifier}"), Size::Unknown);
            return self.bean(qualifier).unwrap_or_else(unknown);
        }
        let named = (!self.configured).then(|| self.bean("taskExecutor")).flatten();
        named.unwrap_or_else(|| Pool::new("default".to_string(), Size::Unknown))
    }

    /// The pool a value is.
    pub fn of(&self, program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Pool {
        let identity = Origins::new(flow).identity(value);
        let [at] = identity.terminals.items() else {
            return Pool::default();
        };
        let at = *at as usize;
        if flow.is(at, GETFIELD) || flow.is(at, GETSTATIC) {
            return flow.field(at).map(|field| self.field(program, field)).unwrap_or_default();
        }
        let bean = flow.call(at).and_then(|call| {
            self.makers.get(&program::key(&call.owner, &call.name, &call.desc)).and_then(|name| self.bean(name))
        });
        bean.unwrap_or_else(|| Pool::new(String::new(), sizes::made(flow, at).unwrap_or_default()))
    }

    /// A field's pool: the one size every store makes, or the bean that is injected.
    fn field(&self, program: &Program, field: &Member) -> Pool {
        let unknown = Pool::new(format!("field:{}.{}", field.owner, field.name), Size::Unknown);
        let Some(node) = program.index.node(&field.owner) else {
            return unknown;
        };
        let Some(declared) = node.class.fields.iter().find(|one| one.name == field.name) else {
            return unknown;
        };
        let (mut made, mut injected, mut other) = (Vec::new(), false, false);
        let mut parameter_name = None;
        for at in 0..node.class.methods.len() {
            let method = program.flow(node, at);
            if !method.analyzed() {
                continue;
            }
            let origins = Origins::new(&method);
            for index in 0..method.len() {
                let store = method.is(index, PUTFIELD) || method.is(index, PUTSTATIC);
                let same = method.field(index).is_some_and(|put| put.owner == field.owner && put.name == field.name);
                if !store || !same {
                    continue;
                }
                let identity = origins.identity(method.operands(index).last().copied());
                if identity.terminals.is_empty() {
                    injected = true;
                    parameter_name = parameter_name.or_else(|| asked(&method, identity.parameters.items()));
                }
                for source in identity.terminals.items() {
                    let source = *source as usize;
                    let bean = method
                        .call(source)
                        .and_then(|call| self.makers.get(&program::key(&call.owner, &call.name, &call.desc)));
                    match (sizes::made(&method, source), bean) {
                        (Some(size), _) => made.push(size),
                        (None, Some(name)) => made.push(self.bean(name).map_or(Size::Unknown, |pool| pool.size)),
                        (None, None) => other |= method.opcode(source) != i32::from(ACONST_NULL),
                    }
                }
            }
        }
        let wired = declared.annotations().any(|a| a.desc.ends_with("/Autowired;") || a.desc.ends_with("/Inject;"));
        let named = qualified(declared.annotations()).or(parameter_name);
        if made.is_empty() && !other && (injected || wired || named.is_some()) {
            let name = named.unwrap_or_else(|| field.name.to_string());
            return self.bean(&name).unwrap_or(unknown);
        }
        match made.first() {
            Some(first) if !injected && !other && made.iter().all(|size| size == first) => {
                Pool { size: *first, ..unknown }
            }
            _ => unknown,
        }
    }
}

/// The bean name a qualifier on the one parameter a stored value comes from asks for.
fn asked(method: &MethodFlow, slots: &[u32]) -> Option<String> {
    let [slot] = slots else { return None };
    let def = method.def();
    let position = (0..descriptor::argument_count(&def.desc)).find(|at| method.parameter_slot(*at) == *slot)?;
    let visible = def.visible_parameter_annotations.get(position).into_iter().flatten();
    qualified(visible.chain(def.invisible_parameter_annotations.get(position).into_iter().flatten()))
}
