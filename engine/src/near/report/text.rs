//! The words of a finding: what differs between the copies, and how to make them one.
mod holes;

use super::group::Group;
use super::{Match, Report, Side, list_names};
use crate::near::findings::Hole;
use crate::near::tree::Tree;

const PARTIAL_RUN: &str = "partial-run";

fn lines((start, end): (i64, i64)) -> String {
    if start == end {
        start.to_string()
    } else {
        format!("{start}-{end}")
    }
}

fn run_lines(found: &Match, side: Side) -> String {
    lines(found.finding.run.expect("a run has lines")[side.side])
}

fn differing(parameters: &[Hole]) -> Vec<(&'static str, usize)> {
    let types = parameters.iter().filter(|hole| !hole.passable).count();
    [("value", parameters.len() - types), ("type", types)]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .collect()
}

fn difference(group: &Group) -> String {
    let found = &group.matches[0];
    if found.finding.verdict == PARTIAL_RUN {
        let [here, other] = found.pair;
        let (mine, theirs) = (run_lines(found, here), run_lines(found, other));
        return format!("in lines {mine} here and {theirs} there");
    }
    if group.parameters.is_empty() {
        return match group.matches.iter().find_map(|found| found.finding.proof) {
            Some("logic") => "apart from how its logic is written (a solver proved both give the same results)",
            Some(_) => "once same-file helper calls are inlined",
            None => "apart from renamed names",
        }
        .to_owned();
    }
    let counted: Vec<String> = differing(&group.parameters)
        .iter()
        .map(|(noun, count)| format!("{count} {noun}{}", if *count == 1 { "" } else { "s" }))
        .collect();
    let example = if group.matches.len() == 1 { "" } else { "such as " };
    let holes = holes::hole_list(&group.parameters);
    format!("apart from {} ({example}{holes})", counted.join(" and "))
}

fn template(group: &Group) -> &'static str {
    if !group.runs.is_empty() {
        return if group.runs.len() > group.units.len() {
            "Extract lines {run} into one function each, and call them from {places}."
        } else {
            "Extract lines {run} into one function, and call it from {places}."
        };
    }
    let parts: Vec<&str> = differing(&group.parameters).iter().map(|(noun, _)| *noun).collect();
    match parts.as_slice() {
        [] => "Keep one, and call it from {places}.",
        ["value"] => "Extract one function that takes the differing values as parameters, and call it from {places}.",
        ["type"] => {
            "Extract one function for {types}, generic or over a shared trait or supertype, and call it from \
             {places}. Pass in what it cannot get from the type, such as a constructor."
        }
        _ => {
            "Extract one function for {types}, generic or over a shared trait or supertype, that takes the \
             differing values as parameters, and call it from {places}. Pass in what it cannot get from the type, \
             such as a constructor."
        }
    }
}

const DECLARING: [&str; 3] = ["declare", "foreach", "parameter"];
const TYPE_SLOTTED: [&str; 4] = ["function", "parameter", "declare", "foreach"];

/// The nodes below a node, types left out.
fn untyped(tree: &Tree) -> Vec<&Tree> {
    let mut found = vec![tree];
    let slot = TYPE_SLOTTED.contains(&&*tree.kind);
    for child in tree.children.iter().skip(usize::from(slot)) {
        found.extend(untyped(child));
    }
    found
}

fn bound_names(tree: &Tree) -> Vec<&str> {
    untyped(tree)
        .into_iter()
        .filter(|node| node.is_bound())
        .filter_map(|node| node.value.as_deref())
        .collect()
}

fn declared_within(value: &Tree) -> Vec<&str> {
    untyped(value)
        .into_iter()
        .filter_map(|node| {
            if DECLARING.contains(&&*node.kind) {
                return node.children.get(1);
            }
            node.children
                .first()
                .filter(|_| node.is("statement") && node.value_is("catch"))
        })
        .flat_map(bound_names)
        .collect()
}

fn unreachable<'h>(parameters: &'h [Hole], copy: Side) -> Vec<&'h str> {
    let tree = &copy.unit.tree;
    let list = tree.children.get(1).filter(|_| tree.is("function"));
    let caller_has = list.map(bound_names).unwrap_or_default();
    parameters
        .iter()
        .filter(|hole| hole.passable)
        .flat_map(|hole| {
            let value = if copy.side == 0 { &hole.left } else { &hole.right };
            let own = declared_within(value);
            bound_names(value)
                .into_iter()
                .filter(|name| !own.contains(name) && !caller_has.contains(name))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn local_value_advice(found: &Match) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for copy in found.pair {
        for name in unreachable(&found.finding.parameters, copy) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
    }
    (!names.is_empty()).then(|| {
        format!(
            " Pass the value that reads {} as a function, because only the extracted function has it.",
            list_names(&names)
        )
    })
}

fn fix(group: &Group, run: &str) -> String {
    let is_pair = group.units.len() == 2;
    let places = if is_pair {
        "both places".to_owned()
    } else {
        format!("all {} places", group.units.len())
    };
    let advice = group
        .matches
        .iter()
        .find_map(|found| local_value_advice(found))
        .unwrap_or_default();
    let filled = template(group)
        .replacen("{run}", run, 1)
        .replacen("{types}", if is_pair { "both types" } else { "all the types" }, 1)
        .replacen("{places}", &places, 1);
    format!("{filled}{advice}")
}

fn report(group: &Group, here: Side, other: String, difference: String, fix: String) -> Report {
    let kind = if group.runs.is_empty() { "" } else { "-run" };
    Report {
        path: here.unit.file.clone(),
        identity: format!("near-duplicate{kind}:{}", group.units.join("|")),
        symbol: here.unit.name.clone(),
        line: here.unit.start,
        name: here.unit.name.clone(),
        other,
        difference,
        fix,
    }
}

fn run_report(group: &Group) -> Report {
    let last = group.units.len() - 1;
    let here = group.runs[last].0;
    let runs_of = |place: usize| {
        let own: Vec<String> = group
            .runs
            .iter()
            .enumerate()
            .filter(|(index, _)| index % group.units.len() == place)
            .map(|(_, (_, run))| lines(*run))
            .collect();
        list_names(&own)
    };
    let others: Vec<String> = group.runs[..last]
        .iter()
        .enumerate()
        .map(|(place, (side, _))| format!("{} ({}:{})", side.unit.name, side.unit.file, runs_of(place)))
        .collect();
    let run = runs_of(last);
    let difference = format!("in lines {run} here");
    report(group, here, list_names(&others), difference, fix(group, &run))
}

fn copy_report(group: &Group) -> Report {
    let found = group.matches.last().expect("a group has a match");
    let [here, first] = found.pair;
    let others: Vec<String> = std::iter::once(first)
        .chain(
            group.matches[..group.matches.len() - 1]
                .iter()
                .map(|other| other.pair[0]),
        )
        .map(|side| format!("{} ({}:{})", side.unit.name, side.unit.file, side.unit.start))
        .collect();
    let run = if found.finding.verdict == PARTIAL_RUN {
        run_lines(found, here)
    } else {
        String::new()
    };
    report(group, here, list_names(&others), difference(group), fix(group, &run))
}

pub(super) fn group_report(group: &Group) -> Report {
    if group.runs.len() > 2 {
        run_report(group)
    } else {
        copy_report(group)
    }
}
