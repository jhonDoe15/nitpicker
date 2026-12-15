//! Collections that the code fixes: a `static final` field that every store of its class initializer sets to a
//! literal list (`List.of`, `Set.of`, `Map.of`, `Arrays.asList`, Kotlin `listOf`, a one-dimensional array of
//! constant length). A loop or a stream over one runs a number of times the source decides, not the data, so its
//! calls are not calls per item. A field set to a list that is filled later, to another method's result, or to an
//! array whose length or elements come from elsewhere (`List.of(pickColumns())`) is not fixed.
use super::method::{MethodFlow, Sources};
use super::origins::Origins;
use super::program::Program;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{
    ANEWARRAY, ARRAYLENGTH, BIPUSH, GETSTATIC, IALOAD, ICONST_5, ICONST_M1, NEWARRAY, PUTSTATIC, SALOAD, SIPUSH,
};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_FINAL;

/// The factories whose result has the elements the call lists, by owner.
const LITERALS: &[(&str, &str)] = &[
    ("java/util/List", "of"),
    ("java/util/Set", "of"),
    ("java/util/Map", "of"),
    ("java/util/Map", "ofEntries"),
    ("java/util/Arrays", "asList"),
    ("kotlin/collections/CollectionsKt", "listOf"),
    ("kotlin/collections/SetsKt", "setOf"),
    ("kotlin/collections/MapsKt", "mapOf"),
];
/// The calls that give the elements of the collection they are called on.
const VIEWS: &[&str] = &[
    "iterator", "listIterator", "spliterator", "stream", "keySet", "values", "entrySet", "map", "filter", "sorted",
    "distinct", "peek",
];

impl Program {
    /// Whether an element node (`Program::element`) takes its element from a fixed collection.
    pub fn from_fixed(&self, flow: &MethodFlow, at: usize) -> bool {
        let array = (i32::from(IALOAD)..=i32::from(SALOAD)).contains(&flow.opcode(at));
        let source = if array { flow.operands(at).first().copied() } else { flow.receiver(at) };
        self.fixed_source(flow, source, 0)
    }

    /// Whether a conditional exit tests a bound of a fixed collection: an operand all of whose producers are its
    /// `length`, `size()` or the `hasNext()` of its iterator.
    pub fn fixed_exit(&self, flow: &MethodFlow, at: usize) -> bool {
        let origins = Origins::new(flow);
        let bound = |at: usize| {
            if flow.is(at, ARRAYLENGTH) {
                return self.fixed_source(flow, flow.operands(at).first().copied(), 0);
            }
            let named = flow.call(at).is_some_and(|call| matches!(&*call.name, "hasNext" | "size"));
            named && self.fixed_source(flow, flow.receiver(at), 0)
        };
        flow.operands(at).iter().any(|operand| {
            let terminals = origins.identity(Some(operand)).terminals;
            !terminals.is_empty() && terminals.items().iter().all(|at| bound(*at as usize))
        })
    }

    /// Whether every producer of the value is a fixed collection, or a view of one.
    pub fn fixed_source(&self, flow: &MethodFlow, value: Option<Sources<'_>>, depth: usize) -> bool {
        let terminals = Origins::new(flow).identity(value).terminals;
        let fixed = |at: &u32| {
            let at = *at as usize;
            let view = flow.call(at).is_some_and(|call| VIEWS.contains(&&*call.name));
            self.fixed_field(flow, at) || (view && depth < 6 && self.fixed_source(flow, flow.receiver(at), depth + 1))
        };
        !terminals.is_empty() && terminals.items().iter().all(fixed)
    }

    /// Whether the node reads a `static final` field of a project class that its initializer sets to a literal list.
    fn fixed_field(&self, flow: &MethodFlow, at: usize) -> bool {
        let Some(field) = flow.field(at).filter(|_| flow.is(at, GETSTATIC)) else { return false };
        let Some(owner) = self.index.node(&field.owner) else { return false };
        let declared = owner.class.fields.iter().find(|declared| declared.name == field.name);
        let constant = ACC_STATIC | ACC_FINAL;
        if declared.is_none_or(|declared| declared.access & constant != constant) {
            return false;
        }
        let Some(init) = owner.class.methods.iter().position(|method| &*method.name == "<clinit>") else {
            return false;
        };
        let init = self.flow(owner, init);
        let stores: Vec<usize> = (0..init.len()).filter(|index| stores_into(&init, *index, field)).collect();
        init.analyzed() && !stores.is_empty() && stores.iter().all(|index| literal_store(&init, *index))
    }
}

fn stores_into(init: &MethodFlow, index: usize, field: &Member) -> bool {
    let target = init.field(index).filter(|_| init.is(index, PUTSTATIC));
    target.is_some_and(|target| target.owner == field.owner && target.name == field.name)
}

/// Whether the store puts a literal list into its field.
fn literal_store(init: &MethodFlow, index: usize) -> bool {
    let origins = Origins::new(init);
    let all = |value: Option<Sources<'_>>, test: &dyn Fn(usize) -> bool| {
        let terminals = origins.identity(value).terminals;
        !terminals.is_empty() && terminals.items().iter().all(|at| test(*at as usize))
    };
    let constant = |at: usize| {
        let opcode = init.opcode(at);
        (i32::from(ICONST_M1)..=i32::from(ICONST_5)).contains(&opcode) || init.is(at, BIPUSH) || init.is(at, SIPUSH)
    };
    let array = |at: usize| (init.is(at, ANEWARRAY) || init.is(at, NEWARRAY)) && all(init.top(at), &constant);
    let factory = |at: usize| {
        let Some(call) = init.call(at).filter(|call| LITERALS.contains(&(&*call.owner, &*call.name))) else {
            return false;
        };
        let kinds = descriptor::arguments(&call.desc);
        let mut arrays = kinds.iter().enumerate().filter(|(_, kind)| kind.starts_with('['));
        arrays.all(|(position, _)| all(init.argument(at, position), &array))
    };
    all(init.operands(index).first().copied(), &|at| array(at) || factory(at))
}
