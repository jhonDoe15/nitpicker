//! Where the copies of one function differ from it: places that differ alike in every copy are one parameter.
use super::Match;
use crate::near::findings::Hole;
use crate::near::tree::Tree;

const UNCHANGED: &str = "-";
const MAX_PARAMETERS: usize = 4;

pub(super) fn holes_from_first(found: &Match) -> Vec<Hole> {
    let turned = found.pair[1].side == 1;
    let mut holes = found.finding.parameters.clone();
    if turned {
        for hole in &mut holes {
            std::mem::swap(&mut hole.left, &mut hole.right);
        }
    }
    holes
}

/// The places of the template that hold a hole, each with the hole and its number.
pub(super) fn places_of(found: &Match) -> Vec<(String, Hole, String)> {
    let holes = holes_from_first(found);
    let mut pending: Vec<(&Tree, String)> = vec![(&found.finding.template, String::new())];
    let mut at = 0;
    while at < pending.len() {
        let (node, path) = pending[at].clone();
        for (index, child) in node.children.iter().enumerate() {
            pending.push((child, format!("{path}.{index}")));
        }
        at += 1;
    }
    pending
        .into_iter()
        .filter(|(node, _)| node.is("hole"))
        .filter_map(|(node, path)| {
            let value = node.value.as_deref().unwrap_or("");
            let number = value.split_once(':').map_or(value, |(_, number)| number);
            let hole = holes.get(number.parse::<usize>().ok()?)?;
            Some((path, hole.clone(), number.to_owned()))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Form {
    size: usize,
    places: Vec<(String, Hole, String)>,
}

impl Form {
    /// One hole per distinct way of differing, in the order the ways first appear.
    pub(super) fn parameters(&self) -> Vec<Hole> {
        let mut uses: Vec<(&str, &Hole)> = Vec::new();
        for (_, hole, used) in &self.places {
            match uses.iter_mut().find(|(known, _)| known == used) {
                Some(known) => known.1 = hole,
                None => uses.push((used, hole)),
            }
        }
        uses.into_iter().map(|(_, hole)| hole.clone()).collect()
    }
}

pub(super) fn joined_form(form: &Form, added: &[(String, Hole, String)]) -> Option<Form> {
    let before = UNCHANGED.repeat(form.size);
    let mut places: Vec<(String, Hole, String)> = form
        .places
        .iter()
        .map(|(path, hole, uses)| {
            let index = added.iter().find(|place| place.0 == *path);
            let index = index.map_or(UNCHANGED, |place| place.2.as_str());
            (path.clone(), hole.clone(), format!("{uses}{index}"))
        })
        .collect();
    for (path, hole, index) in added {
        if !form.places.iter().any(|place| place.0 == *path) {
            places.push((path.clone(), hole.clone(), format!("{before}{index}")));
        }
    }
    let joined = Form {
        size: form.size + 1,
        places,
    };
    (joined.parameters().len() <= MAX_PARAMETERS).then_some(joined)
}
