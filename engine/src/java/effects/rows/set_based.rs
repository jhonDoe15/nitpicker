//! `rows/SetBasedUpdates.java`: `RowsChangedInMemory`, rows loaded by a finder only to set fields on each and
//! save them, or only to delete each, where one update or delete statement would do.
use super::body;
use super::lifecycle;
use super::uses::Uses;
use super::{Rows, simple_name};
use crate::java::bytecode::code::opcodes::ALOAD;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::report::Report;
use crate::java::effects::scopes::Scopes;
use std::collections::HashSet;

pub const RULE: &str = "RowsChangedInMemory";
const SAVES: &[&str] = &["saveAll", "saveAllAndFlush"];
const DELETES: &[&str] = &["deleteAll", "deleteAllInBatch"];

struct SetBasedUpdates<'a> {
    program: &'a Program,
    rows: Rows<'a>,
    transactional: HashSet<usize>,
    report: &'a mut Report,
}

pub fn run(program: &Program, scopes: &Scopes, report: &mut Report) {
    let whole = scopes
        .transactions()
        .into_iter()
        .filter(|scope| scope.label == "@Transactional" && scope.start == 0);
    let transactional = whole.map(|scope| scope.flow.id).collect();
    let mut rule = SetBasedUpdates {
        program,
        rows: Rows::new(program),
        transactional,
        report,
    };
    for flow in program.entries().iter() {
        if !flow.analyzed() {
            continue;
        }
        let mut uses = None;
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            if rule.rows.finder(call) && rule.rows.collection(call) {
                let uses = uses.get_or_insert_with(|| Uses::new(flow));
                rule.check(flow, uses, index, call);
            }
        }
    }
}

impl SetBasedUpdates<'_> {
    fn check(&mut self, flow: &MethodFlow, uses: &Uses, index: usize, call: &Member) {
        let Some(entity) = self.rows.entity_of(call) else {
            return;
        };
        let users = uses.of(index);
        let mut result = None;
        let (mut saved, mut removed) = (false, false);
        let repository = |at: &Member| self.program.kinds.is_repository(&at.owner);
        for user in &users {
            let at = flow.call(*user);
            match at {
                Some(at) if SAVES.contains(&&*at.name) && repository(at) => saved = true,
                Some(at) if DELETES.contains(&&*at.name) && repository(at) => removed = true,
                Some(at) if result.is_none() && self.iterates(at) => result = self.looped(flow, uses, *user, at),
                _ => return,
            }
        }
        let deletes = result.as_ref().map(|result: &body::Result| result.deletes);
        let update = deletes == Some(false) && (saved || self.transactional.contains(&flow.id)) && !removed;
        let delete = (deletes == Some(true) && !saved && !removed)
            || (result.is_none() && removed && !saved && users.len() == 1);
        if !(update || delete) || lifecycle::skips_bulk(self.program, &entity.class.name, delete) {
            return;
        }
        let form = if delete { "delete" } else { "update" };
        let origin = summaries::label(&call.owner, &call.name, &call.desc);
        let detail = format!("{}|{form}|{origin}", flow.name());
        let extra = vec![
            ("form", form.into()),
            ("origin", origin.into()),
            ("entity", simple_name(&entity.class.name).into()),
        ];
        self.report.add(RULE, flow, index, detail, extra);
    }

    fn iterates(&self, call: &Member) -> bool {
        (&*call.name == "iterator" || &*call.name == "forEach")
            && self.program.index.is_subtype(&call.owner, "java/lang/Iterable")
    }

    fn looped(&self, flow: &MethodFlow, uses: &Uses, user: usize, at: &Member) -> Option<body::Result> {
        if &*at.name == "forEach" {
            for lambda in self.program.lambdas(flow).iter() {
                let [body] = &lambda.bodies[..] else { continue };
                if lambda.consumer != Some(user) {
                    continue;
                }
                let count = descriptor::argument_count(&body.def().desc);
                let slot = body.parameter_slot(count.saturating_sub(1));
                if !self.program.lambdas(body).is_empty() {
                    return None;
                }
                let element = |index: usize| body.is(index, ALOAD) && body.var(index) == Some(slot);
                return body::inspect(self.program, body, 0, body.len().saturating_sub(1), &element);
            }
            return None;
        }
        for next in uses.of(user) {
            if !flow.call(next).is_some_and(|call| &*call.name == "next") {
                continue;
            }
            if let Some(found) = self.program.loops(flow).iter().find(|found| found.contains(next)) {
                return body::inspect(self.program, flow, found.start, found.end, &|index| index == next);
            }
        }
        None
    }
}
