use super::sources::many_type;
use super::{Frame, Size, Sizes};
use crate::java::bytecode::code::opcodes::ARETURN;
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::report::Report;
use std::collections::BTreeSet;
use std::rc::Rc;

pub const RULE: &str = "DataSizedCollection";

type Row = (String, String, i32, &'static str, &'static str, String);

struct Probe<'r> {
    rows: BTreeSet<Row>,
    report: &'r mut Report,
}

impl Probe<'_> {
    fn answer(&mut self, flow: &MethodFlow, at: usize, site: &'static str, size: Size) {
        if let Size::Data { from, .. } = &size {
            self.report
                .add(RULE, flow, at, format!("{}|{site}|{from}", flow.name()), Vec::new());
        }
        self.rows.insert(row(flow, at, site, size));
    }
}

fn row(flow: &MethodFlow, at: usize, site: &'static str, size: Size) -> Row {
    let (verdict, from) = match size {
        Size::Data { from, filtered } => (
            "data",
            format!("{from}\t{}", if filtered { "filtered" } else { "whole" }),
        ),
        Size::Fixed => ("fixed", "\t".to_string()),
        Size::Unknown => ("unknown", "\t".to_string()),
    };
    let class = flow.owner_name().replace('/', ".");
    (class, flow.def().name.to_string(), flow.line(at), site, verdict, from)
}

pub fn probe(program: &Program, roots: Vec<String>, report: &mut Report) -> String {
    let sizes = Sizes::new(program, roots);
    let walker = Walker::new(program, false);
    let mut probe = Probe {
        rows: BTreeSet::new(),
        report,
    };
    for flow in program.all().iter() {
        if flow.external || program.imported(flow) || !flow.analyzed() {
            continue;
        }
        sites(&sizes, &walker, flow, &mut probe);
    }
    let lines = probe.rows.iter().map(|(class, method, line, site, verdict, from)| {
        format!("{class}\t{method}\t{line}\t{site}\t{verdict}\t{from}\n")
    });
    lines.collect()
}

fn sites(sizes: &Sizes<'_>, walker: &Walker<'_>, flow: &Rc<MethodFlow>, probe: &mut Probe<'_>) {
    let program = sizes.program;
    for found in program.loops(flow).iter() {
        sizes.steps.set(0);
        if let Some(size) = sizes.looped(&Frame::root(flow.clone()), found, 0) {
            probe.answer(
                flow,
                found.start.max(first_instruction(flow, found.start)),
                "loop",
                size,
            );
        }
    }
    for lambda in program.lambdas(flow).iter() {
        let consumer = lambda
            .consumer
            .filter(|at| flow.call(*at).is_some_and(|call| walker.iterating(call)));
        if let Some(at) = consumer.filter(|at| flow.receiver(*at).is_some()) {
            probe.answer(flow, at, "each", sizes.of(flow, flow.receiver(at)));
        }
    }
    let returns = many_type(sizes, descriptor::returns(&flow.def().desc));
    for at in 0..flow.len() {
        if returns && flow.is(at, ARETURN) {
            probe.answer(flow, at, "return", sizes.of(flow, flow.top(at)));
        }
        let saves = flow.call(at).is_some_and(|call| {
            matches!(&*call.name, "saveAll" | "saveAllAndFlush") && program.kinds.is_repository(&call.owner)
        });
        if saves {
            probe.answer(flow, at, "save", sizes.of(flow, flow.argument(at, 0)));
        }
    }
}

fn first_instruction(flow: &MethodFlow, from: usize) -> usize {
    (from..flow.len()).find(|at| flow.line(*at) > 0).unwrap_or(from)
}
