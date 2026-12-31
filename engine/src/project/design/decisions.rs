//! The rules on decisions that are made in several places: `repeated-policy-decision` and `foreign-state-decision`.
use super::facts::{Callable, Decision, Type, TypeKind};
use super::index::{Index, by_place, grouped, listed, quoted};
use crate::project::by_code_units;
use crate::project::rows::Row;
use rustc_hash::FxHashSet;

pub const REPEATED: &str = "repeated-policy-decision";
pub const FOREIGN: &str = "foreign-state-decision";
/// How many constants an arm treats as one, how many files do so, and how many of them ask a yes or no question.
const LEAST_CONSTANTS: usize = 2;
const LEAST_MODULES: usize = 2;
const LEAST_QUESTIONS: usize = 2;
const LEAST_FIELDS: usize = 2;
const LEAST_SITES: usize = 2;

fn sorted<'f>(names: impl IntoIterator<Item = &'f String>) -> Vec<&'f str> {
    let mut names: Vec<&str> = names.into_iter().map(String::as_str).collect();
    names.sort_by(|left, right| by_code_units(left, right));
    names.dedup();
    names
}

/// An arm that covers several constants of what a callable decides on.
struct Arm<'f> {
    callable: &'f Callable,
    decision: &'f Decision,
    /// The type decided on, or the type of the field.
    owner: &'f Type,
    constants: Vec<&'f str>,
}

fn subject_owner<'f>(subject: &str, index: &Index<'f>) -> Option<(&'f Type, Option<usize>)> {
    if let Some(found) = index.find_type(subject) {
        return Some((found, found.cases.as_ref().map(Vec::len)));
    }
    let (owner, _) = subject.rsplit_once('.')?;
    Some((index.find_type(owner)?, None))
}

fn arms<'f>(callable: &'f Callable, index: &Index<'f>) -> Vec<Arm<'f>> {
    let mut arms = Vec::new();
    for decision in &callable.decisions {
        let Some((owner, cases)) = subject_owner(&decision.subject, index) else {
            continue;
        };
        let groups = decision.groups.iter().map(sorted);
        let judged = groups.filter(|constants| {
            constants.len() >= LEAST_CONSTANTS && cases.is_none_or(|cases| constants.len() < cases)
        });
        arms.extend(judged.map(|constants| Arm {
            callable,
            decision,
            owner,
            constants,
        }));
    }
    arms
}

fn advice(owner: &Type, arms: &[Arm], index: &Index) -> String {
    let form = match owner.kind {
        TypeKind::Enum => "function",
        _ => "method or function",
    };
    let advice = format!(
        "give {} one {form} that answers it, and call it from each place",
        owner.name
    );
    let home = (arms.iter()).find(|arm| !arm.decision.selects && arm.callable.file == owner.file);
    match home {
        Some(home) => format!(
            "{advice}, or call {} if answering it is all that does",
            index.name(home.callable)
        ),
        None => advice,
    }
}

fn repeated(mut arms: Vec<Arm>, index: &Index) -> Option<Row> {
    let files: FxHashSet<&str> = arms.iter().map(|arm| arm.callable.file.as_str()).collect();
    let questions = arms.iter().filter(|arm| !arm.decision.selects).count();
    if files.len() < LEAST_MODULES || questions < LEAST_QUESTIONS {
        return None;
    }
    arms.sort_by(|left, right| {
        by_place(
            (&left.callable.file, left.decision.line),
            (&right.callable.file, right.decision.line),
        )
    });
    let Arm {
        decision,
        owner,
        constants,
        ..
    } = &arms[0];
    let field = decision.subject.strip_prefix(owner.id.as_str()).unwrap_or_default();
    let sites: Vec<String> = (arms.iter())
        .map(|arm| format!("{}:{}", arm.callable.file, arm.decision.line))
        .collect();
    let message = format!(
        "{} decisions over {}{field} treat {} as one case: {}. That grouping is a rule of its own: {}.",
        arms.len(),
        owner.name,
        quoted(constants),
        listed(&sites),
        advice(owner, &arms, index),
    );
    let identity = format!("{}|{}", decision.subject, constants.join(","));
    Some(Row::enforceable(REPEATED, &owner.file, identity, message).line(owner.line))
}

pub fn repeated_policies(index: &Index) -> Vec<Row> {
    let arms = index.callables.iter().flat_map(|callable| arms(callable, index));
    let keyed = arms.map(|arm| ((arm.decision.subject.as_str(), arm.constants.clone()), arm));
    (grouped(keyed).into_iter())
        .filter_map(|arms| repeated(arms, index))
        .collect()
}

/// The fields of another class that a callable decides on.
#[derive(Clone)]
struct Foreign<'f> {
    callable: &'f Callable,
    owner: &'f Type,
    fields: Vec<&'f str>,
    line: usize,
}

fn foreign_reads<'f>(callable: &'f Callable, index: &Index<'f>) -> Vec<Foreign<'f>> {
    let reads = callable.reads.iter().filter_map(|read| {
        let owner = index.find_type(&read.of)?;
        let is_foreign =
            owner.kind == TypeKind::Class && owner.file != callable.file && callable.owner.as_ref() != Some(&owner.id);
        is_foreign.then_some((owner.id.as_str(), (owner, read)))
    });
    (grouped(reads).into_iter())
        .map(|reads| Foreign {
            callable,
            owner: reads[0].0,
            fields: sorted(reads.iter().flat_map(|(_, read)| &read.decided)),
            line: reads[0].1.line,
        })
        .filter(|found| found.fields.len() >= LEAST_FIELDS)
        .collect()
}

/// The callables that decide on the same two fields of a class, for each such pair.
fn sharing<'f>(index: &Index<'f>) -> Vec<Vec<Foreign<'f>>> {
    let deciding = index.callables.iter().filter(|callable| !callable.entry);
    let mut pairs = Vec::new();
    for found in deciding.flat_map(|callable| foreign_reads(callable, index)) {
        for (at, first) in found.fields.iter().enumerate() {
            let others = found.fields[at + 1..].iter();
            pairs.extend(others.map(|second| ((found.owner.id.as_str(), *first, *second), found.clone())));
        }
    }
    let mut groups = grouped(pairs);
    groups.retain(|sites| sites.len() >= LEAST_SITES);
    groups
}

fn foreign(sites: &[Foreign], index: &Index) -> Row {
    let owner = sites[0].owner;
    let is_shared = |field: &&str| sites.iter().all(|site| site.fields.contains(field));
    let fields: Vec<&str> = sites[0].fields.iter().copied().filter(is_shared).collect();
    let places: Vec<String> = sites.iter().map(|site| index.site(site.callable)).collect();
    let message = format!(
        "{} functions outside {name} decide on its {}: {}. {name} already has behaviour; give it a method that \
         answers this question and call that, so the rule lives with the state it reads.",
        sites.len(),
        quoted(&fields),
        listed(&places),
        name = owner.name,
    );
    let identity = format!("{}|{}", owner.id, fields.join(","));
    Row::enforceable(FOREIGN, &owner.file, identity, message).line(owner.line)
}

pub fn foreign_state(index: &Index) -> Vec<Row> {
    let mut seen: FxHashSet<Vec<&str>> = FxHashSet::default();
    let mut rows = Vec::new();
    for mut sites in sharing(index) {
        sites.sort_by(|left, right| by_place((&left.callable.file, left.line), (&right.callable.file, right.line)));
        let ids = sites.iter().map(|site| site.callable.id.as_str());
        let key: Vec<&str> = std::iter::once(sites[0].owner.id.as_str()).chain(ids).collect();
        if seen.insert(key) {
            rows.push(foreign(&sites, index));
        }
    }
    rows
}
