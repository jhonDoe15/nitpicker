mod stores;

use crate::java::bytecode::code::opcodes::{
    ARETURN, ASTORE, ATHROW, GOTO, IINC, IRETURN, ISTORE, NEW, PUTFIELD, PUTSTATIC, RETURN,
};
use crate::java::bytecode::code::{Code, Operand, TryCatch};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_PRIVATE;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::report::Report;
use stores::{OWN_STORES, Silent, is_delete};

pub const RULE: &str = "NotFoundNeverThrown";
const THROWN: &str = "org/springframework/dao/EmptyResultDataAccessException";

const HARMLESS_PACKAGES: &[&str] = &[
    "java/",
    "kotlin/jvm/internal/",
    "org/slf4j/",
    "org/apache/logging/",
    "org/apache/commons/logging/",
    "mu/",
    "io/github/oshai/",
    "org/jboss/logging/",
    "com/google/common/flogger/",
    "org/springframework/http/",
];
const RUNS_GIVEN_CODE: &[&str] = &[
    "java/util/function/",
    "java/lang/Runnable",
    "java/util/concurrent/Callable",
];
const SAYS_NOTHING: &[&str] = &[
    "java/lang/",
    "java/util/logging/",
    "org/slf4j/",
    "org/apache/logging/",
    "org/apache/commons/logging/",
    "mu/",
    "io/github/oshai/",
    "org/jboss/logging/",
    "com/google/common/flogger/",
    "kotlin/Lazy",
    "java/io/PrintStream",
    "org/springframework/dao/",
];
const LOOKUPS: &[&str] = &[
    "existsBy",
    "existsAllBy",
    "findBy",
    "findById",
    "getById",
    "getReferenceById",
    "countBy",
];

fn starts_with_one(owner: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| owner.starts_with(prefix))
}

fn joins_text(flow: &MethodFlow, at: usize) -> bool {
    flow.dynamic(at)
        .is_none_or(|dynamic| dynamic.bootstrap.member.owner.ends_with("/StringConcatFactory"))
}

fn calls_only(program: &Program, call: &Member, harmless: impl Fn(&str) -> bool) -> bool {
    let Some((declaring, method)) = program.declaration(&call.owner, &call.name, &call.desc) else {
        return false;
    };
    let flow = program.flow(&declaring, method);
    let quiet = |at: usize| flow.call(at).is_none_or(|inner| harmless(&inner.owner)) && joins_text(&flow, at);
    flow.len() > 0 && (0..flow.len()).all(quiet) && !is_overridden(program, &declaring.class.name, call)
}

fn runs_the_jdk(owner: &str) -> bool {
    owner.starts_with("java/") && !starts_with_one(owner, RUNS_GIVEN_CODE)
}

fn takes_code(call: &Member) -> bool {
    let parameters = call.desc.split(')').next().unwrap_or_default();
    RUNS_GIVEN_CODE.iter().any(|kind| parameters.contains(kind))
}

fn is_overridden(program: &Program, declaring: &str, call: &Member) -> bool {
    program.index.project_classes().iter().any(|class| {
        let name = &*class.class.name;
        name != declaring
            && program.index.is_subtype(name, declaring)
            && class
                .class
                .methods
                .iter()
                .any(|method| method.access & ACC_PRIVATE == 0 && method.name == call.name && method.desc == call.desc)
    })
}

fn cannot_raise(program: &Program, flow: &MethodFlow, at: usize) -> bool {
    if flow.dynamic(at).is_some() {
        return joins_text(flow, at);
    }
    if let Some(Operand::Type(kind)) = flow.insn(at).map(|insn| &insn.operand)
        && flow.is(at, NEW)
    {
        return !program.index.is_subtype(kind, THROWN);
    }
    let Some(call) = flow.call(at) else { return true };
    if program.index.is_project(&call.owner) {
        return calls_only(program, call, runs_the_jdk);
    }
    starts_with_one(&call.owner, HARMLESS_PACKAGES)
        && !starts_with_one(&call.owner, RUNS_GIVEN_CODE)
        && !takes_code(call)
}

fn looked_up_before(flow: &MethodFlow, delete: usize, repository: &str) -> bool {
    (0..delete).filter_map(|at| flow.call(at)).any(|call| {
        let extension = call.owner.starts_with(OWN_STORES[0]) && &*call.name == "findByIdOrNull";
        extension || (&*call.owner == repository && LOOKUPS.iter().any(|lookup| call.name.starts_with(lookup)))
    })
}

fn says_something(program: &Program, call: &Member) -> bool {
    if program.index.is_project(&call.owner) {
        return !calls_only(program, call, |owner| {
            runs_the_jdk(owner) || starts_with_one(owner, SAYS_NOTHING)
        });
    }
    !starts_with_one(&call.owner, SAYS_NOTHING)
}

fn answers(program: &Program, flow: &MethodFlow, handler: usize, end: usize) -> bool {
    let mut caught = false;
    for at in handler..end {
        let Some(insn) = flow.insn(at) else { continue };
        let opcode = insn.opcode;
        if opcode == ASTORE && !caught {
            caught = true;
            continue;
        }
        let stays = |target: usize| (handler..end).contains(&target);
        if opcode == RETURN || (opcode == GOTO && !flow.jump(at).is_some_and(stays)) {
            return false;
        }
        let gives = opcode == ATHROW
            || (IRETURN..=ARETURN).contains(&opcode)
            || (ISTORE..=ASTORE).contains(&opcode)
            || matches!(opcode, PUTFIELD | PUTSTATIC | IINC);
        let acts = flow.call(at).is_some_and(|call| says_something(program, call));
        if gives || acts {
            return true;
        }
    }
    false
}

/// Where the handler of these blocks ends: where a `finally` starts to guard it, or where the `try` goes on.
fn handler_end(flow: &MethodFlow, code: &Code, blocks: &[&TryCatch]) -> usize {
    let handler = blocks[0].handler;
    let finally = |from: u32| {
        code.try_catch
            .iter()
            .find(|block| block.kind.is_none() && block.start == from)
    };
    if let Some(finally) = finally(handler) {
        return finally.end as usize;
    }
    if finally(blocks[0].start).is_some() {
        return handler as usize;
    }
    let end = blocks.iter().map(|block| block.end as usize).max().unwrap_or(0);
    (end..handler as usize)
        .find(|after| flow.is(*after, GOTO))
        .and_then(|after| flow.jump(after))
        .filter(|target| *target > handler as usize)
        .unwrap_or(flow.len())
}

fn check(
    program: &Program,
    silent: &Silent,
    report: &mut Report,
    flow: &MethodFlow,
    code: &Code,
    blocks: &[&TryCatch],
) {
    let protected = || blocks.iter().flat_map(|block| block.start as usize..block.end as usize);
    let delete = protected().find_map(|at| {
        let call = flow.call(at)?;
        is_delete(program, silent, call).then_some((at, call))
    });
    let Some((at, call)) = delete else { return };
    let others_quiet = protected().all(|other| {
        flow.call(other).is_some_and(|call| is_delete(program, silent, call)) || cannot_raise(program, flow, other)
    });
    let (handler, end) = (blocks[0].handler as usize, handler_end(flow, code, blocks));
    if !others_quiet || looked_up_before(flow, at, &call.owner) || !answers(program, flow, handler, end) {
        return;
    }
    let repository = call.owner.rsplit('/').next().unwrap_or(&call.owner).replace('$', ".");
    let detail = format!("{}|{repository}", flow.name());
    report.add(RULE, flow, at, detail, vec![("repository", repository.into())]);
}

pub fn run(program: &Program, report: &mut Report) {
    let silent = Silent::of(program);
    if !silent.jpa && !silent.any {
        return;
    }
    for flow in program.summarised().iter() {
        let Some(code) = &flow.def().code else { continue };
        let caught: Vec<&TryCatch> = code
            .try_catch
            .iter()
            .filter(|block| block.kind.as_deref() == Some(THROWN))
            .collect();
        let mut handlers: Vec<u32> = caught.iter().map(|block| block.handler).collect();
        handlers.dedup();
        for handler in handlers {
            let blocks: Vec<&TryCatch> = caught
                .iter()
                .copied()
                .filter(|block| block.handler == handler)
                .collect();
            check(program, &silent, report, flow, code, &blocks);
        }
    }
}
