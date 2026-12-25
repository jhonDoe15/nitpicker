use super::entries::{Entries, Handler, Route};
use crate::engine::source::read_text;
use crate::stated::facts::is_generated;
use crate::typescript::resolve::Modules;
use crate::typescript::value_flow::{Export, Exported, Module, Project};
use oxc_span::{GetSpan, Span};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

const PAYING: [&str; 10] = [
    "paymentIntents",
    "checkout.sessions",
    ".charges",
    "shippingRates",
    "prices.create",
    "razorpay",
    "Razorpay",
    "mercadopago",
    "paypal",
    "/v2/checkout/orders",
];
const PROVIDERS: [&str; 4] = ["stripe", "paypal", "razorpay", "mercadopago"];
const LOADED_LATE: [&str; 2] = ["import(", "require("];

fn pays(text: &str) -> bool {
    let joined: String = text.chars().filter(|found| !found.is_whitespace()).collect();
    PAYING.iter().any(|word| joined.contains(word))
}

pub fn files(project: &Path, names: &[String]) -> Vec<String> {
    let files: Vec<(PathBuf, bool)> = names
        .par_iter()
        .map(|name| {
            let path = project.join(name);
            let text = read_text(&path).unwrap_or_default();
            let found = !is_generated(&text) && pays(&text);
            (path, found)
        })
        .collect();
    if !files.iter().any(|(_, found)| *found) {
        return Vec::new();
    }
    let modules = Modules::shared();
    let imports: Vec<Vec<PathBuf>> = files
        .par_iter()
        .map(|(path, _)| {
            modules
                .sources(path)
                .iter()
                .filter_map(|source| modules.followed(source, path))
                .collect()
        })
        .collect();
    let mut importers: HashMap<&Path, Vec<usize>> = HashMap::new();
    for (at, found) in imports.iter().enumerate() {
        found
            .iter()
            .for_each(|target| importers.entry(target.as_path()).or_default().push(at));
    }
    let mut queue: Vec<usize> = (0..files.len()).filter(|at| files[*at].1).collect();
    let mut reached: HashSet<usize> = queue.iter().copied().collect();
    while let Some(at) = queue.pop() {
        for importer in importers.get(files[at].0.as_path()).into_iter().flatten() {
            if reached.insert(*importer) {
                queue.push(*importer);
            }
        }
    }
    let mut reached: Vec<usize> = reached.into_iter().collect();
    reached.sort_unstable();
    reached.into_iter().map(|at| names[at].clone()).collect()
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Step {
    Name(usize, String),
    Whole(usize),
}

#[derive(Default)]
pub struct Reach {
    dead: HashSet<Step>,
}

fn words(text: &str) -> BTreeSet<&str> {
    let part = |found: char| found.is_alphanumeric() || found == '_' || found == '$';
    text.split(|found| !part(found))
        .filter(|word| !word.is_empty())
        .collect()
}

fn source<'a>(module: &Module<'a>, span: Span) -> &'a str {
    &module.text[span.start as usize..span.end as usize]
}

fn read<'a>(project: &Project<'a>, module: usize, text: &str, next: &mut Vec<Step>) -> bool {
    if pays(text) || LOADED_LATE.iter().any(|word| text.contains(word)) {
        return true;
    }
    let found = &project.modules[module];
    let known = |word: &&str| found.tops.contains_key(*word) || found.imports.contains_key(*word);
    let named = words(text).into_iter().filter(known);
    next.extend(named.map(|word| Step::Name(module, word.to_string())));
    false
}

fn import<'a>(project: &mut Project<'a>, from: usize, path: &str, name: Option<&str>, next: &mut Vec<Step>) -> bool {
    let Some(target) = project.follow(from, path) else {
        return PROVIDERS.iter().any(|provider| path.contains(provider));
    };
    let Some(name) = name else {
        next.push(Step::Whole(target));
        return false;
    };
    match project.find(target, name, 0) {
        Some(Exported::Here(module, local)) if local != "*" => next.push(Step::Name(module, local)),
        Some(_) => next.push(Step::Whole(target)),
        None => {}
    }
    false
}

fn whole<'a>(project: &mut Project<'a>, module: usize, next: &mut Vec<Step>) -> bool {
    let found = project.modules[module].clone();
    let passed_on = found.exports.values().filter_map(|export| match export {
        Export::From(source, name) => Some((source, name.as_deref())),
        Export::Local(_) => None,
    });
    let mut pays = read(project, module, found.text, next);
    for (source, name) in passed_on {
        pays |= import(project, module, source, name, next);
    }
    for source in &found.stars {
        pays |= import(project, module, source, None, next);
    }
    pays
}

fn open<'a>(project: &mut Project<'a>, step: &Step, next: &mut Vec<Step>) -> bool {
    match step {
        Step::Whole(module) => whole(project, *module, next),
        Step::Name(module, name) => {
            let found = project.modules[*module].clone();
            if let Some(wanted) = found.imports.get(name.as_str()) {
                return import(project, *module, &wanted.source, wanted.name.as_deref(), next);
            }
            let span = found.tops.get(name.as_str()).map(GetSpan::span);
            span.is_some_and(|span| read(project, *module, source(&found, span), next))
        }
    }
}

impl Reach {
    fn text<'a>(&mut self, project: &mut Project<'a>, module: usize, text: &str) -> bool {
        let mut next = Vec::new();
        if read(project, module, text, &mut next) {
            return true;
        }
        let mut seen = HashSet::new();
        while let Some(step) = next.pop() {
            if self.dead.contains(&step) || !seen.insert(step.clone()) {
                continue;
            }
            if open(project, &step, &mut next) {
                return true;
            }
        }
        self.dead.extend(seen);
        false
    }

    pub fn handler<'a>(
        &mut self,
        project: &mut Project<'a>,
        entries: &Entries<'a>,
        handler: &Handler<'a>,
        routes: &[&Route<'a>],
    ) -> bool {
        let found = project.modules[handler.module].clone();
        let span = handler
            .class
            .map_or_else(|| handler.function.span(), |class| class.span);
        if self.text(project, handler.module, source(&found, span)) {
            return true;
        }
        let own = handler.gates.iter().map(|gate| (handler.module, gate.span()));
        let routed = super::run::applying(entries, routes);
        let routed = routed
            .iter()
            .flat_map(|route| route.gates.iter().map(|gate| (route.module, gate.span())));
        let gates: Vec<(usize, Span)> = own.chain(routed).collect();
        gates.into_iter().any(|(module, span)| {
            let found = project.modules[module].clone();
            self.text(project, module, source(&found, span))
        })
    }
}
