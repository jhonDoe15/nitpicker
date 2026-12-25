//! `rules/LazyRelation.java`: `LazyRelationInLoop`, a lazy JPA relation read once per row of a query that did not
//! fetch it, in the loop itself or in a helper the row is passed to.
use super::entities::{Entities, Relation};
use super::queries::{Origin, Queries};
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::jdk;
use crate::java::effects::kinds::summaries;
use crate::java::effects::report::Report;
use std::collections::HashMap;
use std::rc::Rc;

pub const RULE: &str = "LazyRelationInLoop";
const KEEPING: &[&str] = &[
    "stream",
    "parallelStream",
    "filter",
    "sorted",
    "distinct",
    "limit",
    "skip",
    "peek",
    "toList",
    "getContent",
    "asSequence",
    "asIterable",
    "unmodifiableList",
    "takeWhile",
    "dropWhile",
];
const DEPTH: usize = 12;
const H_INVOKESTATIC: u8 = 6;

/// The relations a method reads on each of its parameters, as a `HashMap<Integer, List<Relation>>`.
type Touches = Vec<(usize, Vec<Relation>)>;

/// The method that makes a function object whose body is a flow, and the function object.
struct Outer {
    flow: Rc<MethodFlow>,
    uses: Rc<Vec<Use>>,
    at: usize,
}

struct LazyRelation<'a> {
    program: &'a Program,
    entities: &'a Entities<'a>,
    queries: Queries<'a>,
    walker: Walker<'a>,
    report: &'a mut Report,
    outers: HashMap<usize, Outer>,
    touches: HashMap<String, Touches>,
}

/// Every row needs a relation of an entity, so a view without one is not gone over. A dependency class that
/// another module summarises is still read for what its methods touch, but gets no rows here.
pub fn run(program: &Program, entities: &Entities, report: &mut Report) {
    let queries = Queries::new(program, entities);
    let walker = Walker::new(program, false);
    let mut rule = LazyRelation {
        program,
        entities,
        queries,
        walker,
        report,
        outers: HashMap::new(),
        touches: HashMap::new(),
    };
    let flows = if entities.any_relation() {
        program.all()
    } else {
        Rc::default()
    };
    for flow in flows.iter() {
        let uses = program.lambdas(flow);
        for (at, lambda) in uses.iter().enumerate() {
            for body in &lambda.bodies {
                rule.outers.entry(body.id).or_insert_with(|| Outer {
                    flow: flow.clone(),
                    uses: uses.clone(),
                    at,
                });
            }
        }
    }
    for _ in 0..3 {
        flows
            .iter()
            .filter(|flow| flow.analyzed())
            .for_each(|flow| rule.summarize(flow));
    }
    for flow in flows.iter().filter(|flow| !program.imported(flow) && flow.analyzed()) {
        rule.check(flow);
        rule.helpers(flow);
    }
}

fn receiver_of(flow: &MethodFlow, index: usize) -> Option<Sources<'_>> {
    if flow.is(index, INVOKESTATIC) {
        flow.argument(index, 0)
    } else {
        flow.receiver(index)
    }
}

fn parameter(flow: &MethodFlow, origins: &Origins, value: Option<Sources<'_>>) -> Option<usize> {
    let slots = origins.identity(Some(value?)).parameters;
    let count = descriptor::argument_count(&flow.def().desc);
    (0..count).find(|position| slots.contains(flow.parameter_slot(*position)))
}

fn simple(kind: &str) -> String {
    kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".")
}

impl LazyRelation<'_> {
    fn summarize(&mut self, flow: &MethodFlow) {
        let key = program::key(flow.owner_name(), &flow.def().name, &flow.def().desc);
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            let relation = match flow.is(index, INVOKESTATIC) {
                true => None,
                false => self.entities.relation(&call.owner, &call.name, &call.desc),
            };
            if let Some(relation) = relation.filter(|relation| !relation.batched) {
                if self.initialized(flow, &origins, index, relation) {
                    let parameter = parameter(flow, &origins, flow.receiver(index));
                    self.touch(&key, parameter, relation.clone());
                }
            }
            for (position, relations) in self.touched(&call.owner, &call.name, &call.desc) {
                let parameter = parameter(flow, &origins, flow.argument(index, position));
                relations
                    .into_iter()
                    .for_each(|found| self.touch(&key, parameter, found));
            }
        }
    }

    fn touch(&mut self, key: &str, parameter: Option<usize>, relation: Relation) {
        let Some(parameter) = parameter else { return };
        let touches = self.touches.entry(key.to_string()).or_default();
        let at = match touches.iter().position(|(known, _)| *known == parameter) {
            Some(at) => at,
            None => {
                touches.push((parameter, Vec::new()));
                touches.len() - 1
            }
        };
        if !touches[at].1.contains(&relation) {
            touches[at].1.push(relation);
        }
    }

    /// What the method a call resolves to reads on its parameters, in the order the Java pass's map iterates.
    fn touched(&self, owner: &str, name: &str, desc: &str) -> Touches {
        if self.touches.is_empty() || !self.program.index.is_project(owner) {
            return Vec::new();
        }
        let Some((declaring, method)) = self.program.declaration(owner, name, desc) else {
            return Vec::new();
        };
        let def = declaring.method(method);
        let key = program::key(&declaring.class.name, &def.name, &def.desc);
        self.touches.get(&key).cloned().map(jdk::by_number).unwrap_or_default()
    }

    fn helpers(&mut self, flow: &MethodFlow) {
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            for (position, relations) in self.touched(&call.owner, &call.name, &call.desc) {
                let origin = self.element(flow, &origins, index, flow.argument(index, position));
                self.add(flow, index, origin, &relations, Some(call));
            }
        }
        for lambda in self.program.lambdas(flow).iter() {
            let Some(handle) = &lambda.reference else { continue };
            let tag = match flow.dynamic(lambda.index).and_then(|made| made.arguments.get(1)) {
                Some(Const::Handle(made)) => made.tag,
                _ => 0,
            };
            let unbound = tag != H_INVOKESTATIC && lambda.captured == 0;
            let Some(consumer) = lambda.consumer.filter(|_| !unbound) else {
                continue;
            };
            if !flow.call(consumer).is_some_and(|call| self.walker.iterating(call)) {
                continue;
            }
            let touched = self.touched(&handle.owner, &handle.name, &handle.desc);
            if let Some((_, relations)) = touched.into_iter().find(|(position, _)| *position == 0) {
                let origin = self.source(flow, &origins, receiver_of(flow, consumer), 0);
                self.add(flow, lambda.index, origin, &relations, Some(handle));
            }
        }
    }

    fn add(
        &mut self,
        flow: &MethodFlow,
        index: usize,
        origin: Option<Origin>,
        relations: &[Relation],
        via: Option<&Member>,
    ) {
        let Some(origin) = origin else { return };
        let Some(relation) = relations
            .iter()
            .find(|candidate| !origin.fetched.contains(&candidate.name))
        else {
            return;
        };
        let entity = simple(&relation.entity);
        let mut extra = vec![
            ("entity", entity.clone().into()),
            ("relation", relation.name.clone().into()),
            ("collection", relation.collection.into()),
            ("origin", origin.label.into()),
        ];
        if let Some(via) = via {
            extra.push(("via", summaries::label(&via.owner, &via.name, &via.desc).into()));
        }
        let detail = format!("{}|{entity}.{}", flow.name(), relation.name);
        self.report.add(RULE, flow, index, detail, extra);
    }

    fn check(&mut self, flow: &MethodFlow) {
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(call) = flow.call(index).filter(|_| !flow.is(index, INVOKESTATIC)) else {
                continue;
            };
            let Some(relation) = self.entities.relation(&call.owner, &call.name, &call.desc) else {
                continue;
            };
            if relation.batched || !self.initialized(flow, &origins, index, relation) {
                continue;
            }
            let origin = self.element(flow, &origins, index, flow.receiver(index));
            self.add(flow, index, origin, std::slice::from_ref(relation), None);
        }
    }

    /// Whether the relation the getter returns is used for more than its identifier.
    fn initialized(&self, flow: &MethodFlow, origins: &Origins, getter: usize, relation: &Relation) -> bool {
        for index in getter + 1..flow.len() {
            let Some(call) = flow.call(index).filter(|call| &*call.name != "<init>") else {
                continue;
            };
            let statical = flow.is(index, INVOKESTATIC);
            if statical && !call.owner.starts_with("kotlin/collections/") {
                continue;
            }
            let value = if statical {
                flow.argument(index, 0)
            } else {
                flow.receiver(index)
            };
            if value.is_none() || !origins.identity(value).terminals.contains(getter as u32) {
                continue;
            }
            let identifier = !relation.collection
                && relation
                    .target
                    .as_deref()
                    .is_some_and(|target| self.entities.identifier(target, &call.name));
            if !identifier {
                return true;
            }
        }
        false
    }

    /// The query the row a value holds comes from, when the value is one element of a loop over them that repeats `at`.
    fn element(&self, flow: &MethodFlow, origins: &Origins, at: usize, value: Option<Sources<'_>>) -> Option<Origin> {
        let identity = origins.identity(Some(value?));
        let loops = self.program.loops(flow);
        let index = &self.program.index;
        for terminal in identity.terminals.items() {
            let terminal = *terminal as usize;
            let Some(call) = flow.call(terminal) else { continue };
            if !loops.iter().any(|found| found.contains(terminal) && found.repeats(at)) {
                continue;
            }
            let origin = if &*call.name == "next" && index.is_subtype(&call.owner, "java/util/Iterator") {
                self.iterated(flow, origins, flow.receiver(terminal))
            } else if &*call.name == "get" && index.is_subtype(&call.owner, "java/util/List") {
                self.source(flow, origins, flow.receiver(terminal), 0)
            } else {
                None
            };
            if origin.is_some() {
                return origin;
            }
        }
        let outer = self.outers.get(&flow.id)?;
        let parameters = descriptor::argument_count(&flow.def().desc);
        if parameters == 0 || !identity.parameters.contains(flow.parameter_slot(parameters - 1)) {
            return None;
        }
        self.callback(outer)
    }

    fn iterated(&self, flow: &MethodFlow, origins: &Origins, iterator: Option<Sources<'_>>) -> Option<Origin> {
        let terminals = origins.identity(iterator).terminals;
        terminals.items().iter().find_map(|terminal| {
            let terminal = *terminal as usize;
            let made = flow.call(terminal).is_some_and(|call| &*call.name == "iterator");
            if made {
                self.source(flow, origins, receiver_of(flow, terminal), 0)
            } else {
                None
            }
        })
    }

    fn callback(&self, outer: &Outer) -> Option<Origin> {
        let flow = &outer.flow;
        let consumer = outer.uses[outer.at].consumer?;
        if !flow.analyzed() || !flow.call(consumer).is_some_and(|call| self.walker.iterating(call)) {
            return None;
        }
        self.source(flow, &Origins::new(flow), receiver_of(flow, consumer), 0)
    }

    fn source(&self, flow: &MethodFlow, origins: &Origins, value: Option<Sources<'_>>, depth: usize) -> Option<Origin> {
        if depth > DEPTH {
            return None;
        }
        for terminal in origins.identity(Some(value?)).terminals.items() {
            let terminal = *terminal as usize;
            if let Some(origin) = self.queries.origin(flow, terminal) {
                return Some(origin);
            }
            if flow.call(terminal).is_some_and(|call| KEEPING.contains(&&*call.name)) {
                if let Some(origin) = self.source(flow, origins, receiver_of(flow, terminal), depth + 1) {
                    return Some(origin);
                }
            }
        }
        None
    }
}
