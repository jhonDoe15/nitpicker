//! Copies that one function can replace, grouped, so that each group is one finding.
mod places;
mod runs;

use super::{Match, Side};
use crate::near::findings::Hole;
use crate::near::tree::compare_text;
use places::{Form, holes_from_first, joined_form, places_of};
use std::collections::HashSet;
use std::rc::Rc;

pub(super) struct Group<'u> {
    pub(super) units: Vec<String>,
    pub(super) matches: Vec<Rc<Match<'u>>>,
    pub(super) parameters: Vec<Hole>,
    pub(super) runs: Vec<(Side<'u>, (i64, i64))>,
}

/// Who is linked to whom, in the order the links came.
#[derive(Default)]
struct Links<'u> {
    order: Vec<String>,
    of: std::collections::HashMap<String, Vec<(String, Rc<Match<'u>>)>>,
}

impl<'u> Links<'u> {
    fn set(&mut self, unit: &str, other: &str, found: &Rc<Match<'u>>) {
        if !self.of.contains_key(unit) {
            self.order.push(unit.to_owned());
        }
        let linked = self.of.entry(unit.to_owned()).or_default();
        match linked.iter_mut().find(|(known, _)| known == other) {
            Some(known) => known.1 = found.clone(),
            None => linked.push((other.to_owned(), found.clone())),
        }
    }

    fn of(&self, unit: &str) -> &[(String, Rc<Match<'u>>)] {
        self.of.get(unit).map_or(&[], Vec::as_slice)
    }

    fn unlink(&mut self, unit: &str, others: &HashSet<String>) {
        if let Some(linked) = self.of.get_mut(unit) {
            linked.retain(|(other, _)| !others.contains(other));
        }
    }
}

struct Copy<'u> {
    unit: String,
    found: Rc<Match<'u>>,
    is_linked: bool,
}

fn is_equal(found: &Match) -> bool {
    found.finding.verdict == "same"
}

fn copies_of<'u>(
    first: &str,
    links: &Links<'u>,
    copy_of: &mut impl FnMut(&str, &str) -> Option<Match<'u>>,
) -> Vec<Copy<'u>> {
    let later = |unit: &str| -> Vec<(String, Rc<Match<'u>>)> {
        links
            .of(unit)
            .iter()
            .filter(|(other, _)| compare_text(first, other).is_lt())
            .cloned()
            .collect()
    };
    let mut copies: Vec<Copy> = later(first)
        .into_iter()
        .map(|(unit, found)| Copy {
            unit,
            found,
            is_linked: true,
        })
        .collect();
    let mut tried: HashSet<String> = copies.iter().map(|copy| copy.unit.clone()).collect();
    let mut at = 0;
    while at < copies.len() {
        let untried: Vec<String> = later(&copies[at].unit)
            .into_iter()
            .map(|(unit, _)| unit)
            .filter(|unit| !tried.contains(unit))
            .collect();
        for unit in untried {
            let found = copy_of(first, &unit);
            tried.insert(unit.clone());
            if let Some(found) = found {
                copies.push(Copy {
                    unit,
                    found: Rc::new(found),
                    is_linked: false,
                });
            }
        }
        at += 1;
    }
    copies
}

#[derive(Default)]
struct Family<'u> {
    form: Form,
    copies: Vec<Copy<'u>>,
}

fn families_of(mut copies: Vec<Copy>) -> Vec<Family> {
    copies.sort_by(|left, right| {
        is_equal(&left.found)
            .cmp(&is_equal(&right.found))
            .then_with(|| compare_text(&left.unit, &right.unit))
    });
    let mut families: Vec<Family> = Vec::new();
    for copy in copies {
        let places = places_of(&copy.found);
        let joined = families
            .iter()
            .enumerate()
            .find_map(|(at, family)| joined_form(&family.form, &places).map(|form| (at, form)));
        if let Some((at, form)) = joined {
            families[at].form = form;
            families[at].copies.push(copy);
            continue;
        }
        let mut family = Family::default();
        if let Some(form) = joined_form(&family.form, &places) {
            family.form = form;
            family.copies.push(copy);
        }
        families.push(family);
    }
    families.retain(|family| family.copies.iter().any(|copy| copy.is_linked));
    families
}

fn unlink_copies(families: &[Family], links: &mut Links) {
    let equal: Vec<&String> = families
        .iter()
        .flat_map(|family| &family.copies)
        .filter(|copy| is_equal(&copy.found))
        .map(|copy| &copy.unit)
        .collect();
    for family in families {
        let units: HashSet<String> = family
            .copies
            .iter()
            .map(|copy| &copy.unit)
            .chain(equal.iter().copied())
            .cloned()
            .collect();
        for unit in &units {
            links.unlink(unit, &units);
        }
    }
}

fn sorted(mut units: Vec<String>) -> Vec<String> {
    units.sort_by(|left, right| compare_text(left, right));
    units
}

fn group_of<'u>(first: &str, mut family: Family<'u>) -> Group<'u> {
    let parameters = match family.copies.as_slice() {
        [only] => holes_from_first(&only.found),
        _ => family.form.parameters(),
    };
    let units = std::iter::once(first.to_owned())
        .chain(family.copies.iter().map(|copy| copy.unit.clone()))
        .collect();
    family
        .copies
        .sort_by(|left, right| compare_text(&left.unit, &right.unit));
    Group {
        units: sorted(units),
        matches: family.copies.into_iter().map(|copy| copy.found).collect(),
        parameters,
        runs: Vec::new(),
    }
}

pub(super) fn copy_groups<'u>(
    matches: Vec<Match<'u>>,
    mut copy_of: impl FnMut(&str, &str) -> Option<Match<'u>>,
) -> Vec<Group<'u>> {
    let (partial, whole): (Vec<Match>, Vec<Match>) = matches
        .into_iter()
        .partition(|found| found.finding.verdict == "partial-run");
    let mut links = Links::default();
    let mut selves = Vec::new();
    for found in whole {
        let found = Rc::new(found);
        let [left, right] = found.finding.units.clone();
        if left == right {
            selves.push(found);
        } else {
            links.set(&left, &right, &found);
            links.set(&right, &left, &found);
        }
    }
    let mut groups = runs::run_groups(partial);
    groups.extend(selves.into_iter().map(|found| Group {
        units: sorted(found.finding.units.to_vec()),
        parameters: holes_from_first(&found),
        matches: vec![found],
        runs: Vec::new(),
    }));
    for first in sorted(links.order.clone()) {
        let families = families_of(copies_of(&first, &links, &mut copy_of));
        unlink_copies(&families, &mut links);
        groups.extend(families.into_iter().map(|family| group_of(&first, family)));
    }
    groups.sort_by(|left, right| compare_text(&left.units.join("|"), &right.units.join("|")));
    groups
}
