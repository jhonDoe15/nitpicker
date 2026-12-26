//! A part of a list on its way to a call inside something the loop makes for it: a map or a parameter object
//! (`Map.of("ids", part)`, `new Filter(part)`, `values.put("ids", part)`, `Filter.builder().ids(part).build()`).
use super::slices::{COPIES, Repeat};
use super::{COLLECTIONS, LoopIo};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{AASTORE, ANEWARRAY, CHECKCAST, INVOKEDYNAMIC, INVOKESTATIC, NEW, SWAP};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;

/// The calls that give a map, an entry or a text holding what they are given.
const WRAPS: &[&str] = &[
    "of",
    "ofEntries",
    "entry",
    "singletonMap",
    "mapOf",
    "mutableMapOf",
    "to",
    "join",
    "joinToString",
    "addValue",
    "build",
];
const DEPTH: usize = 6;

/// What a pass of one loop, or a lambda run per element, makes: the nodes of that pass and the test for a part.
struct Parcels<'p> {
    flow: &'p MethodFlow,
    origins: &'p Origins<'p>,
    pass: Range<usize>,
    /// The loops of the pass, such as the one an inlined `part.map { ... }` runs.
    inner: Vec<Loop>,
    /// Whether a class is a `java.util.Collection`.
    gathering: &'p dyn Fn(&str) -> bool,
    part: &'p dyn Fn(Option<Sources<'_>>) -> bool,
    /// The test for a part the code shows to be one, which the steps through a call or a lambda start from.
    proven: &'p dyn Fn(Option<Sources<'_>>) -> bool,
    /// What each node was answered at each depth, so that values that feed each other are followed once.
    wrapped: RefCell<HashMap<(usize, usize, bool), bool>>,
    /// Whether the node at hand fed a call whose result is being looked at.
    found: Cell<bool>,
}

impl LoopIo<'_> {
    /// Whether the call is given a part of a list, also inside a map or a parameter object made for it.
    pub(super) fn parcelled(
        &self,
        flow: &MethodFlow,
        origins: &Origins<'_>,
        index: usize,
        repeat: Option<&Repeat<'_>>,
    ) -> bool {
        let pass = repeat.map_or(0..flow.len(), |repeat| repeat.found.start..repeat.found.end + 1);
        let taken = |call: usize| match repeat {
            Some(repeat) => self.loop_parcel(repeat, call),
            None => self.lambda_parcel(flow, origins, call),
        };
        let mut steps = vec![index];
        while let Some(step) = steps.pop() {
            if taken(step) {
                return true;
            }
            steps.extend(
                pass.clone()
                    .filter(|later| *later > step && continues(flow, origins, step, *later)),
            );
        }
        false
    }

    /// Whether the call runs in a function-object body run once per element, and in no loop inside that body.
    pub(super) fn by_element(&self, flow: &MethodFlow, index: usize) -> bool {
        let loops = self.program.loops(flow);
        let repeated = loops
            .iter()
            .any(|found| found.repeats(index) && !found.paging && !found.fixed);
        let (entered, outer) = (self.entered.get(&flow.id).copied(), self.outer.get(&flow.id).copied());
        let declared = self.declared.get(&flow.id).copied().unwrap_or(0);
        !repeated && entered == Some(true) && outer == Some(false) && declared > 0
    }

    /// The loops of the method that lie in the pass and are not the loop of the pass itself.
    fn inside(&self, flow: &MethodFlow, pass: Range<usize>) -> Vec<Loop> {
        let within = |found: &&Loop| pass.contains(&found.start) && found.end < pass.end && found.start > pass.start;
        self.program.loops(flow).iter().filter(within).cloned().collect()
    }

    fn parcels<'p>(
        &self,
        flow: &'p MethodFlow,
        origins: &'p Origins<'p>,
        pass: Range<usize>,
        part: &'p dyn Fn(Option<Sources<'_>>) -> bool,
        proven: &'p dyn Fn(Option<Sources<'_>>) -> bool,
        gathering: &'p dyn Fn(&str) -> bool,
    ) -> Parcels<'p> {
        let inner = self.inside(flow, pass.clone());
        let (wrapped, found) = (RefCell::default(), Cell::default());
        Parcels {
            flow,
            origins,
            pass,
            inner,
            gathering,
            part,
            proven,
            wrapped,
            found,
        }
    }

    fn lambda_parcel(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize) -> bool {
        let kinds = descriptor::arguments(&flow.def().desc);
        if !self.by_element(flow, index) || !kinds.last().is_some_and(|kind| self.collection(kind)) {
            return false;
        }
        let slot = flow.parameter_slot(kinds.len() - 1);
        let part = |value: Option<Sources<'_>>| origins.identity(value).parameters.contains(slot);
        let partitioned = self.partitioned.contains(&flow.id);
        let proven = |value: Option<Sources<'_>>| partitioned && part(value);
        let gathering = |name: &str| self.program.index.is_subtype_of_any(name, &["java/util/Collection"]);
        self.parcels(flow, origins, 0..flow.len(), &part, &proven, &gathering)
            .taken_by(index)
    }

    /// A part is a slice the loop strides to, or the loop's own element when the code casts it to a collection.
    fn loop_parcel(&self, repeat: &Repeat<'_>, index: usize) -> bool {
        let (flow, origins) = (repeat.flow, repeat.origins);
        let pass = repeat.found.start..repeat.found.end + 1;
        let casts = |cast: usize, at: u32| match flow.insn(cast).map(|insn| &insn.operand) {
            Some(Operand::Type(kind)) if flow.is(cast, CHECKCAST) => {
                origins.identity(flow.top(cast)).terminals.contains(at)
                    && self.program.index.is_subtype_of_any(kind, COLLECTIONS)
            }
            _ => false,
        };
        let collection = |at: u32| pass.clone().any(|cast| casts(cast, at));
        let is_part = |at: &u32| repeat.strided(*at as usize) || (repeat.own(*at as usize) && collection(*at));
        let part = |value: Option<Sources<'_>>| origins.identity(value).terminals.items().iter().any(is_part);
        let proven = |value: Option<Sources<'_>>| {
            origins
                .identity(value)
                .terminals
                .items()
                .iter()
                .any(|at| repeat.proven(*at as usize))
        };
        let gathering = |name: &str| self.program.index.is_subtype_of_any(name, &["java/util/Collection"]);
        self.parcels(flow, origins, pass.clone(), &part, &proven, &gathering)
            .taken_by(index)
    }
}

/// Whether the call is the next step of the query that the earlier step built (`client.sql(...).param("ids", part)`):
/// a method of the same class, or of a class nested in the same one, on what that step returned.
fn continues(flow: &MethodFlow, origins: &Origins<'_>, step: usize, later: usize) -> bool {
    let outer = |at: usize| {
        flow.call(at)
            .map(|call| call.owner.split('$').next().unwrap_or_default().to_string())
    };
    let made = |call: usize| origins.identity(flow.receiver(call)).terminals.contains(step as u32);
    !flow.is(later, INVOKESTATIC) && outer(later).is_some() && outer(step) == outer(later) && made(later)
}

impl Parcels<'_> {
    /// Whether an argument of the call is a part, or something made in this pass that holds one.
    fn taken_by(&self, call: usize) -> bool {
        self.given(call, 0)
    }

    fn given(&self, call: usize, depth: usize) -> bool {
        let count = self
            .flow
            .call(call)
            .map_or(0, |call| descriptor::argument_count(&call.desc));
        (0..count).any(|position| self.holds(self.flow.argument(call, position), depth + 1))
    }

    fn holds(&self, value: Option<Sources<'_>>, depth: usize) -> bool {
        if depth > DEPTH {
            return false;
        }
        let made = |at: &u32| self.pass.contains(&(*at as usize)) && self.wraps(*at as usize, depth);
        let part = if self.found.get() { self.proven } else { self.part };
        part(value) || self.origins.identity(value).terminals.items().iter().any(made)
    }

    fn wraps(&self, at: usize, depth: usize) -> bool {
        let key = (at, depth, self.found.get());
        if let Some(known) = self.wrapped.borrow().get(&key) {
            return *known;
        }
        self.wrapped.borrow_mut().insert(key, false);
        let answer = self.opened(at, depth);
        self.wrapped.borrow_mut().insert(key, answer);
        answer
    }

    fn opened(&self, at: usize, depth: usize) -> bool {
        let flow = self.flow;
        if flow.is(at, NEW) {
            return self.filled(at, depth) || self.gathered(at, depth);
        }
        if flow.is(at, SWAP) {
            return flow.operands(at).iter().any(|one| self.holds(Some(one), depth + 1));
        }
        if flow.is(at, ANEWARRAY) {
            let stores = |store: usize| flow.is(store, AASTORE) && self.same(flow.operands(store).first().copied(), at);
            let stored = |store: usize| self.holds(flow.operands(store).get(2).copied(), depth + 1);
            return self.pass.clone().any(|store| stores(store) && stored(store));
        }
        if flow.calls_one_of(at, COPIES) {
            return self.holds(flow.operands(at).first().copied(), depth + 1);
        }
        (flow.calls_one_of(at, WRAPS) && (self.given(at, depth) || self.chained(at, depth))) || self.found_by(at, depth)
    }

    /// Whether the call gave a collection back for a part, such as the rows the query of the part found. One such
    /// call is looked through, not a chain of them, so that results that feed each other stay quick.
    fn found_by(&self, at: usize, depth: usize) -> bool {
        let returned = self.flow.call(at).map(|call| descriptor::returns(&call.desc));
        let collected = returned.and_then(descriptor::object_name);
        if self.found.get() || !collected.is_some_and(|name| (self.gathering)(name)) {
            return false;
        }
        self.found.set(true);
        let given = self.given(at, depth);
        self.found.set(false);
        given
    }

    /// Whether an earlier step of the chain that ends at the call is given a part, or starts at an object that is.
    fn chained(&self, at: usize, depth: usize) -> bool {
        if depth > DEPTH || self.flow.is(at, INVOKESTATIC) {
            return false;
        }
        let step = |before: &u32| {
            let before = *before as usize;
            let called = self.flow.call(before).is_some();
            let given = called && (self.given(before, depth) || self.chained(before, depth + 1));
            self.pass.contains(&before) && (given || (self.flow.is(before, NEW) && self.filled(before, depth)))
        };
        self.origins
            .identity(self.flow.receiver(at))
            .terminals
            .items()
            .iter()
            .any(step)
    }

    /// Whether a loop over a part adds to the new object: `for (Row row : part) { ids.add(row.id()); }`, which is also
    /// what Kotlin compiles `part.map { it.id }` to.
    fn gathered(&self, made: usize, depth: usize) -> bool {
        let flow = self.flow;
        let adds = |at: usize| flow.calls_one_of(at, &["add"]) && self.receives(at, made);
        let iterates = |test: usize| {
            let iterators = self.origins.identity(flow.receiver(test)).terminals;
            let over = |at: &u32| {
                let at = *at as usize;
                flow.calls_one_of(at, &["iterator"]) && self.holds(flow.receiver(at), depth + 1)
            };
            flow.calls_one_of(test, &["hasNext"]) && iterators.items().iter().any(over)
        };
        self.visited(made, depth)
            || self.inner.iter().any(|found| {
                let mut body = found.start..=found.end;
                body.clone().any(adds) && body.any(iterates)
            })
    }

    /// Whether a lambda run over a part gets the new object: `part.forEach(row -> ids.add(row.id()))`.
    fn visited(&self, made: usize, depth: usize) -> bool {
        let flow = self.flow;
        let captures = |lambda: &u32| {
            let lambda = *lambda as usize;
            flow.is(lambda, INVOKEDYNAMIC) && flow.operands(lambda).iter().any(|one| self.same(Some(one), made))
        };
        self.pass.clone().any(|at| {
            flow.calls_one_of(at, &["forEach"])
                && self.proven_holds(flow.receiver(at), depth + 1)
                && self
                    .origins
                    .identity(flow.argument(at, 0))
                    .terminals
                    .items()
                    .iter()
                    .any(captures)
        })
    }

    /// `holds`, of a part the code shows to be one.
    fn proven_holds(&self, value: Option<Sources<'_>>, depth: usize) -> bool {
        let before = self.found.replace(true);
        let held = self.holds(value, depth);
        self.found.set(before);
        held
    }

    /// Whether the object is the receiver of the call, also when the code swaps the receiver and the argument first, as
    /// Kotlin does around an inlined `map`.
    fn receives(&self, call: usize, made: usize) -> bool {
        let receivers = self.origins.identity(self.flow.receiver(call)).terminals;
        receivers.items().iter().any(|at| {
            let at = *at as usize;
            at == made || self.flow.is(at, SWAP) && self.flow.operands(at).iter().any(|one| self.same(Some(one), made))
        })
    }

    /// Whether the constructor, or a call that puts something into the new object, is given a part.
    fn filled(&self, made: usize, depth: usize) -> bool {
        let fills = |at: usize| {
            let named = self.flow.call(at).is_some_and(|call| {
                let setter = call
                    .name
                    .strip_prefix("set")
                    .is_some_and(|rest| rest.starts_with(char::is_uppercase));
                setter || matches!(&*call.name, "<init>" | "put" | "putAll" | "add" | "addAll" | "addValue")
            });
            named && !self.flow.is(at, INVOKESTATIC) && self.same(self.flow.receiver(at), made)
        };
        self.pass.clone().any(|at| fills(at) && self.given(at, depth))
    }

    fn same(&self, value: Option<Sources<'_>>, made: usize) -> bool {
        self.origins.identity(value).terminals.contains(made as u32)
    }
}
