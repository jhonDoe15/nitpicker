//! `deleted/InMemory.java`: `DeletedItemInMemory`, a loop over loaded rows of a soft-deleted entity that does not
//! test the flag, where most such loops of that entity do.
use super::query_reads::QueryReads;
use super::{SoftDelete, simple};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{CHECKCAST, GETFIELD, INVOKESTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{Annotated, internal_name};
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::jdk;
use crate::java::effects::jpa::entities::Entities;
use crate::java::effects::kinds::summaries;
use crate::java::effects::races::repositories::Repositories;
use crate::java::effects::report::Report;
use regex::Regex;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;

pub const RULE: &str = "DeletedItemInMemory";
const MIN_UNITS: usize = 5;
const SHARE: usize = 80;
const FILTERS: &[&str] = &[
    "Lorg/hibernate/annotations/SQLRestriction;",
    "Lorg/hibernate/annotations/Where;",
    "Lorg/hibernate/annotations/Filter;",
];
const H_INVOKESTATIC: u8 = 6;
static INCLUDING: LazyLock<Regex> = LazyLock::new(|| {
    let ending = r"(?:\r\n|[\n\r\x{85}\x{2028}\x{2029}])?\z";
    Regex::new(&format!(
        "(?:Including|Include|Includes|With)Deleted(?:Items|Elements|List|Rows|Records|Entries)?{ending}"
    ))
    .expect("pattern")
});

/// `InMemory.Unit`: a method that loops over rows of an entity, the call the rows come from, and whether it tests
/// the flag.
struct Unit {
    flow: Rc<MethodFlow>,
    entity: String,
    source: usize,
    guarded: bool,
}

struct InMemory<'a> {
    program: &'a Program,
    soft: &'a SoftDelete<'a>,
    entities: &'a Entities<'a>,
    report: &'a mut Report,
    walker: Walker<'a>,
    repositories: Repositories<'a>,
    filtered_reads: HashSet<String>,
    already_reported: &'a HashSet<String>,
}

pub fn run(
    program: &Program,
    soft: &SoftDelete,
    entities: &Entities,
    already_reported: &HashSet<String>,
    report: &mut Report,
) {
    let mut rule = InMemory {
        program,
        soft,
        entities,
        report,
        walker: Walker::new(program, false),
        repositories: Repositories::new(program),
        filtered_reads: HashSet::new(),
        already_reported,
    };
    for read in QueryReads::new(program, soft).declared() {
        if soft.of(&read.entity).iter().any(|flag| flag.mentioned_in(&read.text)) {
            let declaring = read.declaring.as_deref().unwrap_or("");
            rule.filtered_reads
                .insert(program::key(declaring, &read.name, &read.desc));
        }
    }
    let mut units: Vec<(String, Vec<Unit>)> = Vec::new();
    for flow in program.summarised().iter() {
        if !flow.analyzed() || flow.external || program.index.is_external(flow.owner_name()) {
            continue;
        }
        for unit in rule.units(flow) {
            match units.iter_mut().find(|(entity, _)| *entity == unit.entity) {
                Some((_, known)) => known.push(unit),
                None => units.push((unit.entity.clone(), vec![unit])),
            }
        }
    }
    for (_, all) in jdk::by_text(units) {
        let guarded = all.iter().filter(|unit| unit.guarded).count();
        if all.len() < MIN_UNITS || guarded * 100 < all.len() * SHARE {
            continue;
        }
        for unit in all.iter().filter(|unit| !unit.guarded) {
            rule.add(unit, guarded, all.len());
        }
    }
}

fn includes_deleted(call: &Member) -> bool {
    INCLUDING.is_match(&call.name)
}

impl InMemory<'_> {
    fn units(&self, flow: &Rc<MethodFlow>) -> Vec<Unit> {
        let lambdas = self.program.lambdas(flow);
        let bodies: Vec<Rc<MethodFlow>> = lambdas
            .iter()
            .flat_map(|lambda| lambda.bodies.iter().cloned())
            .collect();
        let mut elements = self.cast_in_loops(flow);
        for lambda in lambdas.iter() {
            elements.extend(self.elements_of(flow, lambda));
        }
        let mut seen = HashSet::new();
        elements.retain(|entity| seen.insert(entity.clone()));
        let units = elements.into_iter().filter_map(|entity| {
            let (source, is_filtered) = self.source(flow, &entity)?;
            let guarded = is_filtered || self.checks(flow, &bodies, &entity);
            Some(Unit {
                flow: flow.clone(),
                entity,
                source,
                guarded,
            })
        });
        units.collect()
    }

    /// The soft-deleted entities a loop of the method casts to.
    fn cast_in_loops(&self, flow: &MethodFlow) -> Vec<String> {
        let loops = self.program.loops(flow);
        let casts = (0..flow.len()).filter(|index| flow.is(*index, CHECKCAST));
        casts
            .filter_map(|index| match &flow.insn(index)?.operand {
                Operand::Type(cast) => Some((index, cast)),
                _ => None,
            })
            .filter(|(index, cast)| self.soft.is_flagged(cast) && loops.iter().any(|found| found.contains(*index)))
            .map(|(_, cast)| cast.to_string())
            .collect()
    }

    /// The soft-deleted entities a lambda or method reference is called with for each element.
    fn elements_of(&self, flow: &MethodFlow, lambda: &Use) -> Vec<String> {
        let consumer = lambda.consumer.and_then(|at| flow.call(at));
        if !consumer.is_some_and(|call| self.walker.iterating(call)) {
            return Vec::new();
        }
        let mut found = Vec::new();
        if let Some(reference) = &lambda.reference {
            let made = flow.dynamic(lambda.index).and_then(|made| made.arguments.get(1));
            let is_static = matches!(made, Some(Const::Handle(made)) if made.tag == H_INVOKESTATIC);
            if !is_static && lambda.captured == 0 {
                found.push(reference.owner.to_string());
            }
        }
        found.extend(lambda.bodies.iter().filter_map(|body| {
            let last = descriptor::arguments(&body.def().desc)
                .last()
                .map(|last| internal_name(last))?;
            Some(last.to_string())
        }));
        found.retain(|entity| self.soft.is_flagged(entity));
        found
    }

    /// The first call that reads rows of the entity, and whether its query leaves the deleted ones out. Nothing when a
    /// relation of the entity is restricted or meant to include them.
    fn source(&self, flow: &MethodFlow, entity: &str) -> Option<(usize, bool)> {
        for index in 0..flow.len() {
            let Some(call) = flow.call(index).filter(|_| !flow.is(index, INVOKESTATIC)) else {
                continue;
            };
            let relation = self.entities.relation(&call.owner, &call.name, &call.desc);
            if relation.is_some_and(|relation| relation.collection && relation.target.as_deref() == Some(entity)) {
                let is_left_out = self.restricted(call) || includes_deleted(call);
                return (!is_left_out).then_some((index, false));
            }
            if self.program.kinds.is_repository(&call.owner)
                && self.repositories.entity(&call.owner).as_deref() == Some(entity)
                && !includes_deleted(call)
                && !self.already_reported.contains(&format!("{}#{index}", Self::key(flow)))
            {
                let key = program::key(&call.owner, &call.name, &call.desc);
                return Some((index, self.filtered_reads.contains(&key)));
            }
        }
        None
    }

    fn key(flow: &MethodFlow) -> String {
        program::key(flow.owner_name(), &flow.def().name, &flow.def().desc)
    }

    fn checks(&self, flow: &Rc<MethodFlow>, bodies: &[Rc<MethodFlow>], entity: &str) -> bool {
        for body in bodies.iter().chain(std::iter::once(flow)) {
            if (0..body.len()).any(|index| self.reads(body, index, entity)) {
                return true;
            }
        }
        let references = self.program.lambdas(flow);
        if references
            .iter()
            .filter_map(|lambda| lambda.reference.as_ref())
            .any(|handle| self.named(entity, &handle.owner, &handle.name))
        {
            return true;
        }
        self.passes_through_helper(flow, entity)
    }

    fn passes_through_helper(&self, flow: &Rc<MethodFlow>, entity: &str) -> bool {
        for index in 0..flow.len() {
            let Some(call) = flow
                .call(index)
                .filter(|call| self.program.index.is_project(&call.owner))
            else {
                continue;
            };
            let Some((declaring, method)) = self.program.declaration(&call.owner, &call.name, &call.desc) else {
                continue;
            };
            let Some(target) = self.program.body(&declaring, method) else {
                continue;
            };
            if Rc::ptr_eq(&target, flow) || !target.analyzed() {
                continue;
            }
            let mut bodies = vec![target.clone()];
            self.program
                .lambdas(&target)
                .iter()
                .for_each(|lambda| bodies.extend(lambda.bodies.iter().cloned()));
            if bodies
                .iter()
                .any(|body| (0..body.len()).any(|at| self.reads(body, at, entity)))
            {
                return true;
            }
        }
        false
    }

    fn restricted(&self, getter: &Member) -> bool {
        let name = &*getter.name;
        let bare = ["get", "is"].iter().find_map(|prefix| {
            name.strip_prefix(prefix)
                .filter(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
        });
        let rest = bare.unwrap_or(name);
        let mut letters = rest.chars();
        let Some(first) = letters.next() else { return false };
        let property: String = std::iter::once(jdk::lower(first)).chain(letters).collect();
        let ancestors = self.program.index.ancestors(&getter.owner);
        for kind in std::iter::once(&*getter.owner).chain(ancestors.order.iter().map(|it| &**it)) {
            let Some(node) = self.program.index.node(kind) else {
                continue;
            };
            let fields = node
                .class
                .fields
                .iter()
                .any(|field| *field.name == *property && field.any_annotation(FILTERS).is_some());
            let methods = node
                .class
                .methods
                .iter()
                .any(|method| method.name == getter.name && method.any_annotation(FILTERS).is_some());
            if fields || methods {
                return true;
            }
        }
        false
    }

    fn reads(&self, flow: &MethodFlow, index: usize, entity: &str) -> bool {
        if let Some(call) = flow.call(index) {
            return self.named(entity, &call.owner, &call.name);
        }
        let Some(field) = flow.field(index).filter(|_| flow.is(index, GETFIELD)) else {
            return false;
        };
        self.program.index.is_subtype(entity, &field.owner)
            && self.soft.of(entity).iter().any(|flag| *flag.property == *field.name)
    }

    fn named(&self, entity: &str, owner: &str, name: &str) -> bool {
        if !self.program.index.is_subtype(entity, owner) {
            return false;
        }
        self.soft.of(entity).iter().any(|flag| {
            let mut letters = flag.property.chars();
            let first = letters.next().map(jdk::upper);
            let capital: String = first.into_iter().chain(letters).collect();
            name == flag.property || name == format!("get{capital}") || name == format!("is{capital}")
        })
    }

    fn add(&mut self, unit: &Unit, guarded: usize, total: usize) {
        let Some(flag) = self.soft.of(&unit.entity).first() else {
            return;
        };
        let entity = simple(&unit.entity);
        let call = unit.flow.call(unit.source).expect("a unit's source is a call");
        let extra = vec![
            ("entity", entity.clone().into()),
            ("flag", flag.property.clone().into()),
            ("source", summaries::label(&call.owner, &call.name, &call.desc).into()),
            ("guarded", guarded.into()),
            ("units", total.into()),
        ];
        let detail = format!("{}|{entity}", unit.flow.name());
        self.report.add(RULE, &unit.flow, unit.source, detail, extra);
    }
}
