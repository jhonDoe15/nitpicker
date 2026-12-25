//! Which pool runs a piece of work and how many threads it has: the field or bean the code reads it by, so that two
//! starts can be told to share it, and its size where the code shows it.
mod beans;
mod field;
mod sizes;

use super::values;
use crate::java::bytecode::code::opcodes::{GETFIELD, GETSTATIC};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use beans::Beans;
use std::cell::RefCell;
use std::collections::HashMap;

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

/// The executors of the module's own classes.
#[derive(Default)]
pub struct Pools {
    beans: Beans,
    configured: bool,
    fields: RefCell<HashMap<String, Pool>>,
}

impl Pools {
    pub fn new(program: &Program) -> Pools {
        let mut pools = Pools::default();
        for node in program.index.project_classes() {
            pools.configured |= program.index.is_subtype(&node.class.name, ASYNC_CONFIGURER);
            for (at, method) in node.class.methods.iter().enumerate() {
                pools.beans.add(program, node, at, method);
            }
        }
        pools
    }

    /// The pool an `@Async` method runs on, by the qualifier it names (`default` when it names none).
    pub fn asynchronous(&self, qualifier: &str) -> Pool {
        if qualifier != "default" {
            let unknown = || Pool::new(format!("bean:{qualifier}"), Size::Unknown);
            return self.beans.qualified(qualifier).unwrap_or_else(unknown);
        }
        let named = (!self.configured).then(|| self.beans.default_async()).flatten();
        named.unwrap_or_else(|| Pool::new("default".to_string(), Size::Unknown))
    }

    /// The pool a value is; nothing when a caller may have given it.
    pub fn of(&self, program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Pool {
        let identity = Origins::new(flow).identity(value);
        let [at] = identity.terminals.items() else {
            return Pool::default();
        };
        if values::may_be_given(flow, &identity) {
            return Pool::default();
        }
        let at = *at as usize;
        if flow.is(at, GETFIELD) || flow.is(at, GETSTATIC) {
            return flow
                .field(at)
                .map(|found| field::pool(self, program, found))
                .unwrap_or_default();
        }
        let bean = flow
            .call(at)
            .and_then(|call| self.beans.made_by(&call.owner, &call.name, &call.desc));
        bean.unwrap_or_else(|| Pool::new(String::new(), sizes::made(flow, at).unwrap_or_default()))
    }
}
