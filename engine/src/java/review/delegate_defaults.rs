//! `DelegateSkipsDefaultMethod`: a class that passes the calls of an interface on to a field, but not a default method.
use super::types::{Index, Kind, Method, Type};
use super::{Main, Row, row};
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use serde_json::json;

const MAX_SKIPPED: usize = 3;
const MIN_FORWARDS: usize = 2;

struct Class<'i, 't, 'a> {
    index: &'i Index<'t, 'a>,
    at: usize,
    chain: &'i [usize],
    subclasses: &'i [usize],
    /// The interfaces it implements, each once.
    implemented: Vec<usize>,
}

/// An interface and the ones it extends.
fn with_parents(index: &Index, start: usize) -> Vec<usize> {
    let (mut seen, mut queue) = (Vec::new(), vec![start]);
    let mut next = 0;
    while next < queue.len() {
        let current = queue[next];
        next += 1;
        if !seen.contains(&current) {
            seen.push(current);
            queue.extend(index.interfaces(current));
        }
    }
    seen.retain(|at| index.types[*at].kind == Kind::Interface);
    seen
}

fn implemented(index: &Index, chain: &[usize]) -> Vec<usize> {
    let mut known = FxHashSet::default();
    chain
        .iter()
        .flat_map(|link| index.interfaces(*link))
        .flat_map(|direct| with_parents(index, direct))
        .filter(|at| known.insert(*at))
        .collect()
}

fn instance_methods<'t, 'a>(declared: &'t Type<'a>) -> impl Iterator<Item = &'t Method<'a>> {
    let methods = declared.methods.iter();
    methods.filter(|method| !method.has("static") && !method.has("private"))
}

impl<'t, 'a> Class<'_, 't, 'a> {
    /// The interface of a field that the class implements too.
    fn contract(&self, link: usize, field: &super::types::Field) -> Option<usize> {
        if field.generated || field.array || field.has("static") {
            return None;
        }
        let contract = self.index.resolve(field.kind, link)?;
        self.implemented.contains(&contract).then_some(contract)
    }

    fn forwards_enough(&self, family: &[&Method], delegate: &str) -> bool {
        let own = self.index.types[self.at]
            .methods
            .iter()
            .filter(|method| family.iter().any(|each| each.is_like(method)));
        let (forwards, others): (Vec<&Method>, Vec<&Method>) =
            own.partition(|method| method.forwards_to == Some(delegate));
        forwards.len() >= MIN_FORWARDS && others.len() * 4 <= forwards.len()
    }

    /// The default methods that neither the class nor its relatives write out.
    fn missing(&self, family: &[&'t Method<'a>]) -> Vec<&'a str> {
        let types = &self.index.types;
        let relatives = self.chain.iter().chain(self.subclasses);
        let written: Vec<&Method> = relatives.flat_map(|at| &types[*at].methods).collect();
        let derived = self
            .implemented
            .iter()
            .flat_map(|at| instance_methods(&types[*at]))
            .filter(|method| method.has("default") && !method.self_contained);
        let left: Vec<&Method> = family
            .iter()
            .copied()
            .filter(|method| !method.has("default"))
            .chain(derived)
            .collect();
        let mut known = FxHashSet::default();
        family
            .iter()
            .filter(|method| method.has("default"))
            .filter(|method| !written.iter().chain(&left).any(|each| each.is_like(method)))
            .filter(|method| known.insert((method.name, method.params.len())))
            .map(|method| method.name)
            .collect()
    }

    fn row(&self, main: &[Main]) -> Option<Row> {
        let types = self.index.types;
        let fields = self
            .chain
            .iter()
            .flat_map(|link| types[*link].fields.iter().map(|field| (*link, field)));
        fields.into_iter().find_map(|(link, field)| {
            let contract = self.contract(link, field)?;
            let parents = with_parents(self.index, contract);
            let family: Vec<&Method> = parents.iter().flat_map(|at| instance_methods(&types[*at])).collect();
            if !self.forwards_enough(&family, field.name) {
                return None;
            }
            let missing = self.missing(&family);
            let own = &types[self.at];
            (1..=MAX_SKIPPED).contains(&missing.len()).then(|| {
                let data = json!({
                    "name": own.name,
                    "contract": types[contract].name,
                    "delegate": field.name,
                    "missing": missing,
                });
                row(main[own.file.main].display, own.line, data)
            })
        })
    }
}

pub fn rows(main: &[Main], index: &Index) -> Vec<Row> {
    let chains: Vec<Vec<usize>> = (0..index.types.len())
        .into_par_iter()
        .map(|at| match index.types[at].kind {
            Kind::Class => index.class_chain(at),
            _ => Vec::new(),
        })
        .collect();
    let mut subclasses: Vec<Vec<usize>> = vec![Vec::new(); chains.len()];
    for (at, chain) in chains.iter().enumerate() {
        for parent in chain.iter().skip(1) {
            subclasses[*parent].push(at);
        }
    }
    let known = |link: &usize| {
        !index.types[*link].has_superclass()
            || index
                .superclass(*link)
                .is_some_and(|parent| index.types[parent].kind == Kind::Class)
    };
    chains
        .par_iter()
        .enumerate()
        .filter(|(_, chain)| !chain.is_empty() && chain.iter().all(known))
        .filter_map(|(at, chain)| {
            let class = Class {
                index,
                at,
                chain,
                subclasses: &subclasses[at],
                implemented: implemented(index, chain),
            };
            if class.implemented.is_empty() {
                None
            } else {
                class.row(main)
            }
        })
        .collect()
}
