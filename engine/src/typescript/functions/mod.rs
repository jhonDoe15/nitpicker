//! `typescript-functions`: reads the functions of a project, searches them for near duplicates, and answers with the
//! ones the caller still has to judge: those that may be copies, repeat a branch or compare a call with a number.
mod read;

use crate::cli::typescript::ProjectModules;
use crate::near::inline::Helpers;
use crate::near::search::{self, Listed, Prepared};
use crate::near::text::compare_text;
use crate::near::tree::Tree;
use crate::near::{judge, kept, report, search::list_pairs};
use crate::pass::{Kept, Opened, Step};
use rayon::prelude::*;
use read::Function;
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;

const COMMAND: &str = "typescript-functions";

/// A tree the search reads: that of a function, or the one with its helpers' code in place of the calls.
struct Searched {
    function: usize,
    is_variant: bool,
    tree: Tree,
}

/// The functions by their id, then their variants in the same order.
fn searched(functions: &[Function]) -> Vec<Searched> {
    let helpers = Helpers::of(functions.iter().map(Function::labelled));
    let mut order: Vec<usize> = (0..functions.len()).collect();
    order.sort_by(|left, right| compare_text(&functions[*left].id, &functions[*right].id));
    let variant = |function: &usize| {
        helpers.inlined(&functions[*function].labelled()).map(|tree| Searched {
            function: *function,
            is_variant: true,
            tree,
        })
    };
    let variants: Vec<Searched> = order.par_iter().filter_map(variant).collect();
    let originals = order.into_iter().map(|function| Searched {
        function,
        is_variant: false,
        tree: functions[function].tree.clone(),
    });
    originals.chain(variants).collect()
}

/// The two lists of the search: every function, and every function by its variant where it has one.
fn lists(searched: &[Searched]) -> [Vec<Vec<usize>>; 2] {
    let first = searched.partition_point(|entry| !entry.is_variant);
    let mut variants = searched[first..].iter().enumerate().peekable();
    let mixed = searched[..first].iter().enumerate().map(|(at, entry)| {
        let variant = variants.next_if(|(_, variant)| variant.function == entry.function);
        variant.map_or_else(|| vec![at], |(offset, _)| vec![first + offset, at])
    });
    let mixed = mixed.collect();
    [(0..first).map(|at| vec![at]).collect(), mixed]
}

/// A list with only its read members, whose places the pairs name.
fn written_list((members, pairs): &Listed, places: &[Option<usize>]) -> String {
    let mut positions = vec![None; members.len()];
    let mut kept = Vec::new();
    for (at, member) in members.iter().enumerate() {
        if let Some(place) = places[*member] {
            positions[at] = Some(kept.len());
            kept.push(place);
        }
    }
    let position = |at: usize| positions[at].expect("the search reads both functions of a pair");
    let pairs: Vec<[usize; 2]> = pairs
        .iter()
        .map(|(first, second)| [position(*first), position(*second)])
        .collect();
    serde_json::json!({ "members": kept, "pairs": pairs }).to_string()
}

/// The place in the answer of every entry that is written, by its place among all.
fn places(written: &[bool]) -> Vec<Option<usize>> {
    let mut next = 0..;
    written
        .iter()
        .map(|is_written| is_written.then(|| next.next().expect("a place")))
        .collect()
}

/// The output has a line for each kept function, in the order of the
/// files, then one for each tree the search read of those that may be copies, with the place of its function, then the
/// two lists of the search over those trees.
///
/// With the excepted files of the near-duplicate rule, a `{"report"}` line follows for each of its findings over all
/// functions.
fn answer(functions: &[Function], out: &str, excepted: Option<&HashSet<String>>) {
    let searched = searched(functions);
    let mut prepared: Vec<Prepared> = searched
        .par_iter()
        .map(|entry| search::prepare(entry.tree.clone()))
        .collect();
    let units = search::searchables(&mut prepared);
    let lists = lists(&searched);
    let found: Vec<Listed> = lists.iter().map(|choices| list_pairs(choices, &units)).collect();
    drop(units);
    let (is_read, found) = judge::copies(&prepared, &lists, found, &|at| searched[at].tree.clone());
    let is_read: Vec<bool> = is_read
        .into_iter()
        .zip(&prepared)
        .map(|(is_read, unit)| is_read && unit.large())
        .collect();
    let mut is_kept: Vec<bool> = functions
        .par_iter()
        .map(|function| kept::is_judged_alone(&function.file, &function.tree))
        .collect();
    for (entry, is_read) in searched.iter().zip(&is_read) {
        is_kept[entry.function] |= is_read;
    }
    let of_function = places(&is_kept);
    let kept_lines: Vec<String> = (functions.par_iter().zip(&is_kept))
        .filter(|(_, is_kept)| **is_kept)
        .map(|(function, _)| format!("{{\"unit\":{}}}", function.json()))
        .collect();
    let read_lines: Vec<String> = (searched.par_iter().zip(&is_read))
        .filter(|(_, is_read)| **is_read)
        .map(|(entry, _)| {
            let (place, is_variant) = (of_function[entry.function].expect("kept"), entry.is_variant);
            let answer = search::answer(entry.tree.clone());
            format!("{{\"of\":{place},\"variant\":{is_variant},{answer}}}")
        })
        .collect();
    let of_tree = places(&is_read);
    let list_lines = found.iter().map(|list| written_list(list, &of_tree));
    let report_lines = excepted.map_or_else(Vec::new, |excepted| {
        let all = functions.iter().map(Function::reportable).collect();
        let lines = report::report_of(all, excepted);
        lines.iter().map(|line| format!("{{\"report\":{line}}}")).collect()
    });
    let mut sink = crate::cli::args::sink(Some(out));
    for line in kept_lines
        .into_iter()
        .chain(read_lines)
        .chain(list_lines)
        .chain(report_lines)
    {
        writeln!(sink, "{line}").expect("write");
    }
    sink.flush().expect("write");
}

struct Functions {
    modules: ProjectModules,
    read: Kept<Result<Vec<Function>, String>>,
    excepted: Option<HashSet<String>>,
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
        answer(&functions, &self.modules.out, self.excepted.as_ref());
    }
}

/// Reads its arguments as `ProjectModules` does, and `--excepted <file>`, a file name per line as JSON.
pub fn step(args: &[String]) -> Box<dyn Step> {
    let mut rest = args.to_vec();
    let excepted = rest.iter().position(|argument| argument == "--excepted").map(|at| {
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
    });
    let modules = ProjectModules::read(COMMAND, &rest);
    let read = Kept::of(modules.files.len());
    Box::new(Functions {
        modules,
        read,
        excepted,
    })
}
