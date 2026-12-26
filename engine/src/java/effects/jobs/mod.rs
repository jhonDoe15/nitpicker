//! `jobs/JobLoops.java`: `JobLoopWithoutItemIsolation`, a scheduled job, a batch listener or a Quartz job that
//! does database or remote work per item in a loop where one failing item stops the rest.
mod isolation;

use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::{ACC_PUBLIC, ACC_SYNTHETIC};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::report::Report;
use isolation::Isolation;
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "JobLoopWithoutItemIsolation";
const SCHEDULED: &[&str] = &[
    "Lorg/springframework/scheduling/annotation/Scheduled;",
    "Lorg/springframework/scheduling/annotation/Schedules;",
];
const KAFKA: &[&str] = &["Lorg/springframework/kafka/annotation/KafkaListener;"];
const SQS: &[&str] = &["Lio/awspring/cloud/sqs/annotation/SqsListener;"];
const BATCHES: &[&str] = &[
    "java/util/Collection",
    "org/apache/kafka/clients/consumer/ConsumerRecords",
];
const HELPERS: usize = 12;

struct JobLoops<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
    isolation: Isolation<'a>,
}

struct Check<'r, 'a> {
    rule: &'r JobLoops<'a>,
    entry: &'r MethodFlow,
    job: &'static str,
    report: &'r mut Report,
    reported: bool,
}

impl Visitor for Check<'_, '_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx) {
        if !self.reported && ctx.element && !ctx.concurrent && !ctx.later {
            let call = Call {
                flow: flow.clone(),
                index,
                target: call.clone(),
            };
            self.reported = self.rule.unprotected(self.entry, &call, self.job, self.report);
        }
    }
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let rule = JobLoops {
        program,
        summaries,
        isolation: Isolation::new(program, summaries),
    };
    let walker = Walker::new(program, true);
    for entry in program.entries().iter() {
        let Some(job) = rule.job(entry) else { continue };
        for flow in rule.with_helpers(entry) {
            if !flow.analyzed() {
                break;
            }
            let mut check = Check {
                rule: &rule,
                entry,
                job,
                report,
                reported: false,
            };
            walker.walk(&flow, Ctx::NONE, &mut check);
            if check.reported {
                break;
            }
        }
    }
}

impl JobLoops<'_> {
    /// Reports a call that reaches a database or a remote service with nothing around it that keeps a failure to one
    /// element, and tells whether it did.
    fn unprotected(&self, entry: &MethodFlow, call: &Call, job: &str, report: &mut Report) -> bool {
        let (at, target) = (&call.flow, &call.target);
        if *target.owner == *at.owner_name() && self.program.anonymous(&target.owner) {
            return false;
        }
        let kinds = self.summaries.at(self.program, call);
        let Some(kind) = [DATABASE, REMOTE].into_iter().find(|kind| kinds.contains(kind)) else {
            return false;
        };
        let direct = self.program.kinds.direct(&target.owner, &target.name, &target.desc);
        let swallowed = direct.is_none() && self.isolation.swallows(&target.owner, &target.name, &target.desc);
        if swallowed || self.isolation.isolated(at, call.index) {
            return false;
        }
        let path = kinds.get(kind).map_or_default(|path| (**path).clone());
        let detail = format!("{}|{}", entry.name(), path.join(">"));
        let extra = vec![("job", job.into()), ("kind", kind.into()), ("path", path.into())];
        report.add(RULE, at, call.index, detail, extra);
        true
    }

    fn job(&self, flow: &MethodFlow) -> Option<&'static str> {
        let method = flow.def();
        if method.any_annotation(SCHEDULED).is_some() {
            return Some("@Scheduled");
        }
        if method.any_annotation(SQS).is_some() {
            return Some("@SqsListener");
        }
        if method.any_annotation(KAFKA).is_some() && self.batch(method) {
            return Some("@KafkaListener");
        }
        let quartz = &*method.name == "execute"
            && &*method.desc == "(Lorg/quartz/JobExecutionContext;)V"
            && self.program.index.is_subtype(flow.owner_name(), "org/quartz/Job");
        quartz.then_some("Quartz Job")
    }

    fn batch(&self, method: &Method) -> bool {
        let batch = |kind: &str| self.program.index.is_subtype_of_any(kind, BATCHES);
        descriptor::arguments(&method.desc)
            .iter()
            .any(|argument| descriptor::object_name(argument).is_some_and(batch))
    }

    /// The entry and the non-public methods of its class it calls, breadth first, up to a dozen.
    fn with_helpers(&self, entry: &Rc<MethodFlow>) -> Vec<Rc<MethodFlow>> {
        let mut found = vec![entry.clone()];
        let mut position = 0;
        while position < found.len() && found.len() <= HELPERS {
            let caller = found[position].clone();
            for index in 0..caller.len() {
                let helper = caller.call(index).and_then(|call| self.local(&caller, call));
                if let Some(helper) = helper.filter(|helper| !found.iter().any(|known| known.id == helper.id)) {
                    found.push(helper);
                }
            }
            position += 1;
        }
        found
    }

    fn local(&self, caller: &MethodFlow, call: &Member) -> Option<Rc<MethodFlow>> {
        if *call.owner != *caller.owner_name() {
            return None;
        }
        let (owner, at) = self.program.index.declared(&call.owner, &call.name, &call.desc)?;
        let method = owner.method(at);
        let hidden = method.access & ACC_PUBLIC == 0
            && !program::is_abstract(method)
            && !call.name.contains("lambda$")
            && method.access & ACC_SYNTHETIC == 0;
        hidden.then(|| self.program.flow(&caller.owner, at))
    }
}
