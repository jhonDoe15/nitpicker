use super::touched::Touched;
use super::{Candidate, Listed};
use crate::context::state::facts::writes;
use crate::context::state::rust::Types;
use crate::context::state::rust::owners::{self, Code, Found, Target};
use crate::engine::source::ParentTable;

fn concerns(touched: &Touched, owner: &str, fields: &[String]) -> bool {
    touched.names.contains(owner) || fields.iter().any(|it| touched.fields.contains(it))
}

fn reached(candidate: &Candidate, at: usize, touched: &Touched) -> Option<Vec<String>> {
    let descendant = candidate.below.contains(&at);
    let open = candidate.fields.iter().filter(|(_, shown)| *shown || descendant);
    let fields: Vec<String> = open.map(|(name, _)| name.clone()).collect();
    let hit = !fields.is_empty() && concerns(touched, &candidate.owner, &fields);
    hit.then_some(fields)
}

pub fn visits(at: usize, listed: &Listed, candidates: &[Candidate], types: &Types) -> Vec<(usize, Found)> {
    let touched = Touched::of(&listed.file);
    let others = candidates
        .iter()
        .enumerate()
        .filter(|(_, it)| it.matched && it.at != at);
    let wanted: Vec<_> = others
        .filter_map(|(id, it)| Some((id, it, reached(it, at, &touched)?)))
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let root = listed.file.tree.root_node();
    let _parents = ParentTable::of(root);
    let Code { functions, places } = owners::code(&listed.file, root);
    let functions: Vec<_> = functions
        .into_iter()
        .map(|it| (Touched::within(&listed.file, it.0), it))
        .collect();
    wanted
        .into_iter()
        .map(|(id, candidate, fields)| {
            let own = functions
                .iter()
                .filter(|(touched, _)| concerns(touched, &candidate.owner, &fields));
            let functions = own.map(|(_, function)| function.clone()).collect();
            let code = Code {
                functions,
                places: places.clone(),
            };
            let target = Target {
                owner: &candidate.owner,
                fields,
                types,
                foreign: true,
            };
            let mut found = owners::visit(&listed.file, target, &code);
            found.bodies.retain(|body| writes(&body.steps));
            found
                .bodies
                .iter_mut()
                .for_each(|body| body.file = Some(listed.name.clone()));
            (id, found)
        })
        .collect()
}
