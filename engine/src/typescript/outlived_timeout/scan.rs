//! Which files are read: those that wait with a timer, and those that call a function that does.
use super::message;
use super::wait::names_package;
use super::world::at::At;
use super::world::index::Index;
use super::world::names::{Value, exported};
use super::world::{Shelf, World, written};
use crate::cli::typescript::shown;
use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::has_extension;
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use rayon::prelude::*;
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Helpers that call helpers that call helpers.
const MAX_ROUNDS: usize = 5;
/// Groups of files for each thread, so that one slow group does not keep the others waiting.
const GROUPS: usize = 4;

pub fn is_read(name: &str) -> bool {
    let is_support = [".stories.", ".config.", ".d.ts", ".d.mts", ".min."]
        .iter()
        .any(|sign| name.contains(sign));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let is_other_test = ["-spec", "-test", "_spec", "_test"]
        .iter()
        .any(|end| stem.ends_with(end));
    has_extension(name, EXTENSIONS)
        && !is_test(name)
        && !is_other_test
        && !is_support
        && crate::context::command::inside(name)
}

/// Whether a file may hold a wait of its own.
fn waits(text: &str) -> bool {
    let has_timer = text.contains("setTimeout") || text.contains("race(");
    (has_timer && (text.contains("Promise.race") || text.contains("new Promise"))) || names_package(text)
}

fn places<'w>(world: &World<'w>, whole: At<'w>) -> Vec<At<'w>> {
    let is_place = |at: &At<'w>| matches!(at.kind(), AstKind::CallExpression(_) | AstKind::NewExpression(_));
    whole.all().filter(is_place).filter(|_| world.step(1)).collect()
}

/// The new name of `withTimeout as limited` in an import or an export, when it stands for a helper.
fn renamed<'w>(world: &World<'w>, at: At<'w>) -> Option<String> {
    let (old, new) = match at.kind() {
        AstKind::ExportSpecifier(it) => (exported(&it.local), exported(&it.exported)),
        AstKind::ImportSpecifier(it) => (exported(&it.imported), it.local.name.as_str()),
        _ => return None,
    };
    if old == new || new == "default" || !world.index.may_help(old) {
        return None;
    }
    let value = match at.kind() {
        AstKind::ImportSpecifier(it) => world.of_name(at.to(&it.local).name()?)?,
        _ => world.exported(at.file, new)?,
    };
    match value {
        Value::Code(function) if function.is_function() => world.helper(function).map(|_| new.to_string()),
        _ => None,
    }
}

/// The names under which other files may call the helpers of a file, and those that it gives helpers of another file.
fn helper_names(shelf: &Shelf, path: &Path, index: &Index) -> Vec<String> {
    let world = World::new(shelf, index);
    let Some(file) = world.file(path) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for at in places(&world, world.whole(file)) {
        let given = world
            .wait(at)
            .into_iter()
            .flat_map(|wait| wait.works)
            .filter_map(|work| work.given);
        for value in given {
            let Value::Parameter { parameter, .. } = value else {
                continue;
            };
            let function = parameter
                .function()
                .filter(|function| world.helper(*function).is_some());
            found.extend(function.map(|function| world.names_of(function)).unwrap_or_default());
        }
    }
    found.extend(world.whole(file).all().filter_map(|at| renamed(&world, at)));
    found
}

fn checked(shelf: &Shelf, path: &Path, relative: &str, index: &Index, command: &str) -> Option<Vec<Json>> {
    let world = World::new(shelf, index);
    let file = world.file(path)?;
    if is_generated(file.parsed.text) {
        return Some(Vec::new());
    }
    let mut seen = HashSet::new();
    let mut findings = Vec::new();
    for at in places(&world, world.whole(file)) {
        let Some(wait) = world.wait(at) else { continue };
        for found in world.harms(&wait) {
            if found.site.file.number != file.number || !seen.insert(found.site.span().start) {
                continue;
            }
            let subject = world.called(found.site);
            let (harm, text) = message::of(&found, &subject);
            let start = found.site.span().start;
            let (line, column) = (
                file.parsed.lines.line(start),
                file.parsed.lines.column_utf16(file.parsed.text, start) + 1,
            );
            let data = Map::from_iter([
                ("harm".to_string(), json!(harm)),
                ("subject".to_string(), json!(subject)),
            ]);
            findings.push(report::finding(
                relative,
                command,
                (line as usize, column as usize),
                None,
                &text,
                data,
            ));
        }
    }
    Some(if world.is_spent() { Vec::new() } else { findings })
}

/// Runs `read` on each file. Files next to each other import the same ones, so they share what was parsed.
fn each<T: Send>(files: &BTreeSet<PathBuf>, read: impl Fn(&Shelf, &Path) -> T + Sync) -> Vec<T> {
    let files: Vec<&PathBuf> = files.iter().collect();
    let size = files.len().div_ceil(rayon::current_num_threads() * GROUPS).max(1);
    let groups = files.par_chunks(size).map(|group| {
        let (mut rest, mut found) = (group.iter().peekable(), Vec::new());
        while rest.peek().is_some() {
            let allocator = Allocator::default();
            let shelf = Shelf::new(&allocator);
            while let Some(file) = rest.next_if(|_| shelf.has_room()) {
                found.push(read(&shelf, file));
            }
        }
        found
    });
    groups.flatten().collect()
}

pub fn findings(command: &str, project: &Path, names: &[String]) -> (Vec<Json>, Vec<Json>) {
    let files: Vec<PathBuf> = names.iter().map(|name| project.join(name)).collect();
    let is_waiting = |file: &&PathBuf| written(file).is_some_and(|text| waits(&text));
    let mut open: BTreeSet<PathBuf> = files.par_iter().filter(is_waiting).cloned().collect();
    if open.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut index = Index::of(files);
    let mut all = open.clone();
    for _ in 0..MAX_ROUNDS {
        let read = |shelf: &Shelf, file: &Path| {
            crate::engine::guard::file(command, &shown(file, project), || helper_names(shelf, file, &index))
                .unwrap_or_default()
        };
        let named: BTreeSet<String> = each(&open, read)
            .into_iter()
            .flatten()
            .filter(|name| !index.may_help(name))
            .collect();
        if named.is_empty() {
            break;
        }
        open = named.iter().flat_map(|name| index.mentions(name)).cloned().collect();
        all.extend(open.iter().cloned());
        index.helpers.extend(named);
    }
    let read = each(&all, |shelf, file| {
        let relative = shown(file, project);
        let found = crate::engine::guard::file(command, &relative, || checked(shelf, file, &relative, &index, command));
        let lost = |why: &str| report::fact_hand_back(&relative, Reason::Unparsed, Some(why));
        found
            .map_err(|why| lost(&why))
            .and_then(|found| found.ok_or_else(|| lost("cannot parse")))
    });
    let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(found) => findings.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    (findings, hand_backs)
}
