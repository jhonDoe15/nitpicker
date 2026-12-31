//! `typescript-functions`: reads the functions of a project, reports its near duplicates, and answers with the
//! functions the caller still has to judge: those that repeat a branch or compare a call with a number.
mod read;

use crate::cli::typescript::ProjectModules;
use crate::near::{kept, report};
use crate::pass::{Kept, Opened, Step};
use rayon::prelude::*;
use read::Function;
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;

const COMMAND: &str = "typescript-functions";

/// The output has a `{"unit"}` line for each function that the caller judges alone, in the order of the files, then a
/// `{"report"}` line for each near-duplicate finding over all the functions. No finding names a function of an excepted
/// file.
fn answer(functions: &[Function], out: &str, excepted: &HashSet<String>) {
    let unit_lines: Vec<String> = functions
        .par_iter()
        .filter(|function| kept::is_judged_alone(&function.file, &function.tree))
        .map(|function| format!("{{\"unit\":{}}}", function.json()))
        .collect();
    let all = functions.iter().map(Function::reportable).collect();
    let report_lines = report::report_of(all, excepted);
    let mut sink = crate::cli::args::sink(Some(out));
    for line in unit_lines
        .into_iter()
        .chain(report_lines.iter().map(|line| format!("{{\"report\":{line}}}")))
    {
        writeln!(sink, "{line}").expect("write");
    }
    sink.flush().expect("write");
}

struct Functions {
    modules: ProjectModules,
    read: Kept<Result<Vec<Function>, String>>,
    excepted: HashSet<String>,
}

impl Step for Functions {
    fn files(&self) -> Vec<PathBuf> {
        let ProjectModules { links, files, .. } = &self.modules;
        files.iter().map(|file| links.path(file)).collect()
    }

    fn read(&self, at: usize, file: &Opened) {
        let ProjectModules { links, files, .. } = &self.modules;
        self.read.keep(at, read::functions(&files[at], links, file));
    }

    fn finish(self: Box<Self>) {
        let read: Result<Vec<Vec<Function>>, String> = self.read.into_files().collect();
        let read = read.unwrap_or_else(|problem| crate::cli::fail(&format!("{COMMAND}: {problem}")));
        let functions: Vec<Function> = read.into_iter().flatten().collect();
        answer(&functions, &self.modules.out, &self.excepted);
    }
}

/// Reads its arguments as `ProjectModules` does, and `--excepted <file>`, a file name per line as JSON.
pub fn step(args: &[String]) -> Box<dyn Step> {
    let mut rest = args.to_vec();
    let excepted: Option<HashSet<String>> = rest
        .iter()
        .position(|argument| argument == "--excepted")
        .map(|at| {
            let list: Vec<String> = rest.drain(at..(at + 2).min(rest.len())).skip(1).collect();
            let list = list
                .first()
                .unwrap_or_else(|| crate::cli::fail(&format!("{COMMAND}: --excepted needs a file")));
            crate::cli::args::read(list)
                .lines()
                .map(|line| {
                    serde_json::from_str(line).unwrap_or_else(|error| crate::cli::fail(&format!("{COMMAND}: {error}")))
                })
                .collect()
        })
        .unwrap_or_default();
    let modules = ProjectModules::read(COMMAND, &rest);
    let read = Kept::of(modules.files.len());
    Box::new(Functions {
        modules,
        read,
        excepted: excepted.unwrap_or_default(),
    })
}
