//! `deleted/QueryFilter.java`: `SoftDeleteFilterMissing`, a read of a soft-deleted entity that does not filter
//! the flag, where most reads of that entity do.
use super::query_reads::{QueryReads, Read};
use super::{SoftDelete, simple};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::report::Report;
use std::collections::{HashMap, HashSet};

pub const RULE: &str = "SoftDeleteFilterMissing";
const MIN_READS: usize = 5;
const SHARE: usize = 80;

struct QueryFilter<'a> {
    program: &'a Program,
    soft: &'a SoftDelete<'a>,
    report: &'a mut Report,
    reported: HashSet<String>,
}

/// Runs the rule and gives the call sites it reported (`key#node`), which `DeletedItemInMemory` leaves alone.
pub fn run(program: &Program, soft: &SoftDelete, report: &mut Report) -> HashSet<String> {
    let mut rule = QueryFilter {
        program,
        soft,
        report,
        reported: HashSet::new(),
    };
    let source = QueryReads::new(program, soft);
    let mut all = source.declared();
    all.extend(source.inline());
    let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for read in &all {
        let count = counts.entry(&read.entity).or_default();
        count.0 += 1;
        count.1 += usize::from(rule.filtered(read));
    }
    for read in &all {
        let count = counts[read.entity.as_str()];
        if rule.filtered(read) || !(count.0 >= MIN_READS && count.1 * 100 >= count.0 * SHARE) {
            continue;
        }
        match &read.at {
            Some((flow, index)) => rule.add(read, count, flow, *index),
            None => rule.calls_of(read, count),
        }
    }
    rule.reported
}

impl QueryFilter<'_> {
    fn filtered(&self, read: &Read) -> bool {
        self.soft
            .of(&read.entity)
            .iter()
            .any(|flag| flag.mentioned_in(&read.text))
    }

    fn calls_of(&mut self, read: &Read, count: (usize, usize)) {
        let declaring = read.declaring.as_deref().unwrap_or("");
        for flow in self.program.summarised().iter() {
            for index in 0..flow.len() {
                let Some(call) = flow.call(index) else { continue };
                if *call.name == *read.name
                    && *call.desc == *read.desc
                    && self.program.index.is_subtype(&call.owner, declaring)
                {
                    self.add(read, count, flow, index);
                }
            }
        }
    }

    fn add(&mut self, read: &Read, (total, filtered): (usize, usize), flow: &MethodFlow, index: usize) {
        let Some(flag) = self.soft.of(&read.entity).first() else {
            return;
        };
        let def = flow.def();
        self.reported.insert(format!(
            "{}#{index}",
            program::key(flow.owner_name(), &def.name, &def.desc)
        ));
        let entity = simple(&read.entity);
        let detail = format!("{}|{entity}|{}", flow.name(), read.label);
        let extra = vec![
            ("entity", entity.into()),
            ("column", flag.property.clone().into()),
            ("read", read.label.clone().into()),
            ("filtered", filtered.into()),
            ("total", total.into()),
        ];
        self.report.add(RULE, flow, index, detail, extra);
    }
}
