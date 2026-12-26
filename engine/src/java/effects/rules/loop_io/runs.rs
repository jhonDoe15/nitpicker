//! What a call runs, as `IoCallInLoop` counts it: the kind table's answer, but with a jOOQ builder step that runs
//! nothing and a project method that only its own body decides. The other rules keep the table's answer, which tells
//! them what a query writes.
use super::pure::pure_library;
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::{Node, Operand};
use crate::java::effects::classes::index::{ACC_FINAL, ACC_PRIVATE};
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::{Classifier, Sum, Summaries};
use crate::java::effects::kinds::table::DATABASE;
use crate::java::effects::kinds::targets::Call;
use std::rc::Rc;

const DSL: &str = "org/jooq/DSLContext";
const DSL_RUNS: &[&str] = &["fetch", "execute", "batched", "nextval", "currval"];
const EXECUTABLE: &[&str] = &["org/jooq/Query", "org/jooq/Batch"];
const RESULT: &str = "org/jooq/ResultQuery";
const ITERATES: &[&str] = &["stream", "iterator", "forEach", "collect", "fetch"];
const STRING_CONCAT: &str = "java/lang/invoke/StringConcatFactory";

pub fn direct(program: &Program, owner: &str, name: &str, desc: &str) -> Option<&'static str> {
    if own_closed_body(program, owner, name, desc) {
        return None;
    }
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| name.starts_with(prefix));
    let below = |kind: &str| program.index.is_subtype(owner, kind);
    if below(DSL) {
        return starts(DSL_RUNS).then_some(DATABASE);
    }
    let executes = name.starts_with("execute") && EXECUTABLE.iter().any(|kind| below(kind));
    let iterates = starts(ITERATES) && name != "fetchSize" && below(RESULT);
    if executes || iterates {
        return Some(DATABASE);
    }
    program.kinds.direct(owner, name, desc)
}

/// A `private`, `static` or `final` method that a project class declares or inherits from one, whose body calls only
/// project methods and the JDK's in-memory packages: the call runs that body whatever the class implements, so it is
/// I/O only when what the body calls is.
fn own_closed_body(program: &Program, owner: &str, name: &str, desc: &str) -> bool {
    if !program.index.is_project(owner) {
        return false;
    }
    let Some((declaring, method)) = program.declaration(owner, name, desc) else {
        return false;
    };
    let method = declaring.method(method);
    method.access & (ACC_PRIVATE | ACC_STATIC | ACC_FINAL) != 0 && stays_inside(program, method)
}

fn stays_inside(program: &Program, method: &Method) -> bool {
    let Some(code) = method.code.as_ref() else { return false };
    code.nodes
        .iter()
        .filter_map(Node::insn)
        .all(|insn| match &insn.operand {
            Operand::Method(call) => program.index.is_project(&call.owner) || pure_library(&call.owner),
            Operand::Dynamic(call) => &*call.bootstrap.member.owner == STRING_CONCAT,
            _ => true,
        })
}

fn classify(program: &Program, _summaries: &Summaries, call: &Call) -> Option<Sum> {
    let target = &call.target;
    let kind = direct(program, &target.owner, &target.name, &target.desc)?;
    let label = summaries::label(&target.owner, &target.name, &target.desc);
    Some(Sum(vec![(kind.to_string(), Rc::new(vec![label]))]))
}

pub fn classifier() -> Classifier {
    Box::new(classify)
}
