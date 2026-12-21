//! `structure --language <id>` and `reuse --language <id>`: one command for the structure facts and one for the
//! near-duplicate units of every language. Each language keeps its own flags and output; the commands that name the
//! language (`java-structure`, `rust-reuse`...) are the same runs under their older names.
use super::args;

type Run = fn(&[String]);

/// Each language and its structure run.
const STRUCTURE: &[(&str, Run)] = &[("java", crate::java::structure::run), ("rust", crate::rust::cli::structure), ("typescript", super::typescript::structure)];

/// Each language and its reuse run.
const REUSE: &[(&str, Run)] = &[("java", super::java::reuse), ("rust", crate::rust::cli::reuse), ("typescript", super::typescript::reuse)];

/// The language `--language` names and the other arguments, in their order.
fn language(command: &str, runs: &[(&str, Run)], rest: &[String]) -> (Run, Vec<String>) {
    let ids: Vec<&str> = runs.iter().map(|(id, _)| *id).collect();
    let Some(at) = rest.iter().position(|arg| arg == "--language") else {
        args::fail(&format!("{command}: --language is required ({})", ids.join(", ")))
    };
    let Some(id) = rest.get(at + 1) else { args::fail(&format!("{command}: --language needs a value")) };
    let Some((_, run)) = runs.iter().find(|(listed, _)| listed == id) else {
        args::fail(&format!("{command}: no {command} facts for language {id} ({})", ids.join(", ")))
    };
    if rest[at + 2..].iter().any(|arg| arg == "--language") {
        args::fail(&format!("{command}: --language is given twice"))
    }
    let others = rest.iter().enumerate().filter(|(index, _)| *index != at && *index != at + 1).map(|(_, arg)| arg.clone()).collect();
    (*run, others)
}

pub fn structure(rest: &[String]) {
    let (run, others) = language("structure", STRUCTURE, rest);
    run(&others);
}

pub fn reuse(rest: &[String]) {
    let (run, others) = language("reuse", REUSE, rest);
    run(&others);
}
