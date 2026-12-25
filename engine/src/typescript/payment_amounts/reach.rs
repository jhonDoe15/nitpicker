use super::entries::{Entries, Handler, Route};
use crate::engine::source::read_text;
use crate::stated::facts::is_generated;
use crate::typescript::resolve::Modules;
use crate::typescript::value_flow::{Module, Project};
use oxc_span::{GetSpan, Span};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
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

#[derive(Default)]
pub struct Reach {
    seen: HashMap<(usize, String), bool>,
}

fn words(text: &str) -> HashSet<&str> {
    let part = |found: char| found.is_alphanumeric() || found == '_' || found == '$';
    text.split(|found| !part(found))
        .filter(|word| !word.is_empty())
        .collect()
}

fn source<'a>(module: &Module<'a>, span: Span) -> &'a str {
    &module.text[span.start as usize..span.end as usize]
}

impl Reach {
    fn text<'a>(&mut self, project: &mut Project<'a>, module: usize, text: &str) -> bool {
        if pays(text) || LOADED_LATE.iter().any(|word| text.contains(word)) {
            return true;
        }
        words(text).into_iter().any(|word| self.name(project, module, word))
    }

    fn name<'a>(&mut self, project: &mut Project<'a>, module: usize, name: &str) -> bool {
        let found = project.modules[module].clone();
        let declared = found.tops.contains_key(name);
        if !declared && !found.imports.contains_key(name) {
            return false;
        }
        let key = (module, name.to_string());
        if let Some(known) = self.seen.get(&key) {
            return *known;
        }
        self.seen.insert(key.clone(), false);
        let reaches = match found.imports.get(name) {
            Some(import) => self.import(project, module, &import.source, import.name.as_deref()),
            None => {
                let span = found.tops[name].span();
                self.text(project, module, source(&found, span))
            }
        };
        self.seen.insert(key, reaches);
        reaches
    }

    fn import<'a>(&mut self, project: &mut Project<'a>, from: usize, path: &str, name: Option<&str>) -> bool {
        let Some(target) = project.follow(from, path) else {
            return PROVIDERS.iter().any(|provider| path.contains(provider));
        };
        let Some(name) = name else {
            return self.whole(project, target);
        };
        match project.find(target, name, 0) {
            Some(crate::typescript::value_flow::Exported::Here(module, local)) if local != "*" => {
                self.name(project, module, &local)
            }
            Some(_) => self.whole(project, target),
            None => false,
        }
    }

    fn whole<'a>(&mut self, project: &mut Project<'a>, module: usize) -> bool {
        let key = (module, "*".to_string());
        if let Some(known) = self.seen.get(&key) {
            return *known;
        }
        self.seen.insert(key.clone(), false);
        let found = project.modules[module].clone();
        let reaches = self.text(project, module, found.text);
        self.seen.insert(key, reaches);
        reaches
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
