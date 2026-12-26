//! The debug dump of one module's flow facts, as text that the Java pass printed for the same input before it was
//! removed (#3160): per method the loops (with the paging flag and the retry attempts), the function objects
//! with their consumers, the summary, and the producers of the operands of every call.
use super::flow::method::MethodFlow;
use super::flow::program::{self, Program};
use super::kinds::summaries::Summaries;
use std::fmt::Write;

fn position(at: Option<usize>) -> String {
    at.map_or("-1".to_string(), |at| at.to_string())
}

fn operands(out: &mut String, flow: &MethodFlow) {
    for index in (0..flow.len()).filter(|index| flow.call(*index).is_some()) {
        let listed = |operand: &&[u32]| operand.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let all: Vec<String> = flow.operands(index).iter().map(listed).collect();
        writeln!(out, " O {index} {}", all.join("|")).expect("writing to a string");
    }
}

pub fn text(program: &Program, summaries: &Summaries) -> String {
    let mut out = String::new();
    for flow in program.all().iter() {
        let (owner, def) = (flow.owner_name(), flow.def());
        let analyzed = u8::from(flow.analyzed());
        writeln!(
            out,
            "M {owner}.{}{} ext={} name={} file={} analyzed={analyzed}",
            def.name,
            def.desc,
            u8::from(flow.external),
            flow.name(),
            flow.file()
        )
        .expect("writing to a string");
        for found in program.loops(flow).iter() {
            let attempts: Vec<String> = found.attempts.iter().map(|(from, to)| format!("{from}-{to}")).collect();
            writeln!(
                out,
                " L {} {} {} {}",
                found.start,
                found.end,
                u8::from(found.paging),
                attempts.join(",")
            )
            .expect("writing to a string");
        }
        for lambda in program.lambdas(flow).iter() {
            let reference = lambda.reference.as_ref().map_or("-".to_string(), |target| {
                program::key(&target.owner, &target.name, &target.desc)
            });
            let bodies: Vec<String> = lambda
                .bodies
                .iter()
                .map(|body| program::key(body.owner_name(), &body.def().name, &body.def().desc))
                .collect();
            let argument = if lambda.consumer.is_some() {
                lambda.argument.to_string()
            } else {
                "-1".to_string()
            };
            writeln!(
                out,
                " U {} {reference} [{}] {} {argument} {}",
                lambda.index,
                bodies.join(","),
                position(lambda.consumer),
                lambda.captured
            )
            .expect("writing to a string");
        }
        for (kind, path) in summaries.of(program, owner, &def.name, &def.desc).0 {
            writeln!(out, " S {kind} {}", path.join(">")).expect("writing to a string");
        }
        operands(&mut out, flow);
    }
    out
}
