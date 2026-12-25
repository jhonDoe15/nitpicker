//! A part the code shows to be one: an element of what a known library `partition` returns for a size above one, or
//! a slice the loop strides through a list with.
use super::Repeat;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const PARTITIONERS: &[&str] = &[
    "com/google/common/collect/Lists",
    "com/google/common/collect/Iterables",
    "org/apache/commons/collections4/ListUtils",
];

/// Whether the value is what a known `partition` returned, or a stream over it.
pub(in super::super) fn partitioned(flow: &MethodFlow, origins: &Origins<'_>, value: Option<Sources<'_>>) -> bool {
    let cut = |at: usize| {
        let named = flow
            .call(at)
            .is_some_and(|call| &*call.name == "partition" && PARTITIONERS.contains(&&*call.owner));
        let size = origins.identity(flow.argument(at, 1)).terminals;
        let above_one = |size: &u32| int_constant(flow, *size as usize).is_some_and(|size| size > 1);
        named && flow.is(at, INVOKESTATIC) && !size.is_empty() && size.items().iter().all(above_one)
    };
    origins.identity(value).terminals.items().iter().any(|at| {
        let at = *at as usize;
        let streamed = flow.calls_one_of(at, &["stream", "parallelStream"]);
        cut(at)
            || streamed
                && origins
                    .identity(flow.receiver(at))
                    .terminals
                    .items()
                    .iter()
                    .any(|at| cut(*at as usize))
    })
}

impl Repeat<'_> {
    /// Whether the node is a slice the loop strides to, or the loop's own element over a known partition.
    pub(in super::super) fn proven(&self, at: usize) -> bool {
        let (flow, origins) = (self.flow, self.origins);
        let iterator = |made: &u32| {
            let made = *made as usize;
            flow.calls_one_of(made, &["iterator"]) && partitioned(flow, origins, flow.receiver(made))
        };
        let walked = || {
            let receiver = flow.receiver(at);
            partitioned(flow, origins, receiver) || origins.identity(receiver).terminals.items().iter().any(iterator)
        };
        self.strided(at) || self.own(at) && walked()
    }
}
