mod entries;
mod judge;
mod providers;
mod run;
mod words;

use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::lines::LineTable;
use crate::typescript::resolve::Modules;
use crate::typescript::support::each_file::has_extension;
use crate::typescript::value_flow::{Function, Machine, Project, Shape, with_project};
use entries::{Entries, Route};
use judge::{Finding, Judge};
use oxc_ast::ast::Expression;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "payment-amount-from-request";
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

fn reaching_a_payment(project: &Path, names: &[String]) -> Vec<String> {
    let files: Vec<(PathBuf, bool)> = names
        .par_iter()
        .map(|name| {
            let path = project.join(name);
            let text = read_text(&path).unwrap_or_default();
            let pays = !is_generated(&text) && PAYING.iter().any(|word| text.contains(word));
            (path, pays)
        })
        .collect();
    if !files.iter().any(|(_, pays)| *pays) {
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

fn target<'a>(project: &mut Project<'a>, route: &Route<'a>) -> Option<(usize, Function<'a>)> {
    let expression = route.target?;
    let mut judge = Judge::new((route.module, oxc_ast::ast::Span::default()));
    let mut machine = Machine::new(project, &mut judge, (route.module, oxc_ast::ast::Span::default()));
    match machine.evaluate_in(route.module, expression).shape {
        Shape::Function(module, function, _) => Some((module, function)),
        _ => None,
    }
}

fn mounted<'a>(project: &mut Project<'a>, mount: &Route<'a>) -> Vec<usize> {
    let source = project.modules[mount.module].clone();
    let mut found = Vec::new();
    for gate in &mount.gates {
        if let Expression::Identifier(name) = gate
            && let Some(import) = source.imports.get(name.name.as_str())
        {
            found.extend(project.follow(mount.module, &import.source));
        }
    }
    found
}

fn row(relative: &str, text: &str, lines: &LineTable, found: &Finding) -> Value {
    let start = found.place.1.start;
    let at = (lines.line(start) as usize, lines.column_utf16(text, start) as usize + 1);
    let message = format!(
        "`{}` comes from the request and is charged through {} without being compared with a price the server knows, \
         so the buyer can change it and pay almost nothing. Take the price from what the server stores for the item, \
         or compare the two before the payment is created.",
        found.value, found.provider
    );
    report::finding(relative, COMMAND, at, None, &message, Map::new())
}

fn check<'a>(project: &mut Project<'a>, root: &Path, names: &[String]) -> (Vec<Value>, Vec<Value>) {
    let mut hand_backs = Vec::new();
    let mut listed: HashMap<usize, &str> = HashMap::new();
    let mut entries = Entries::default();
    for name in names {
        match project.load(&root.join(name)) {
            Some(module) => {
                listed.insert(module, name);
                let source = project.modules[module].clone();
                entries::collect(module, &source, &mut entries);
            }
            None => hand_backs.push(report::fact_hand_back(name, Reason::Unparsed, Some("cannot parse"))),
        }
    }
    for mount in &mut entries.mounts {
        mount.mounted = mounted(project, mount);
    }
    let targets: Vec<Option<(usize, Function<'a>)>> =
        entries.routes.iter().map(|route| target(project, route)).collect();
    for (module, function) in targets.iter().flatten() {
        entries::registered(*module, *function, &project.modules[*module].clone(), &mut entries);
    }
    let mut found = BTreeMap::new();
    for handler in &entries.handlers {
        let Some(relative) = listed.get(&handler.module) else {
            continue;
        };
        let routes: Vec<&Route> = entries
            .routes
            .iter()
            .zip(&targets)
            .filter(|(route, target)| {
                let here = (handler.module, handler.function.span());
                let written = route.inline.map(|span| (route.module, span));
                written == Some(here) || target.is_some_and(|(module, function)| (module, function.span()) == here)
            })
            .map(|(route, _)| route)
            .collect();
        for finding in run::handler(project, &entries, handler, &routes, relative) {
            let module = project.modules[finding.place.0].clone();
            let Some(relative) = listed.get(&finding.place.0) else {
                continue;
            };
            let lines = LineTable::of(module.text);
            let key = (relative.to_string(), finding.place.1.start);
            found
                .entry(key)
                .or_insert_with(|| row(relative, module.text, &lines, &finding));
        }
    }
    (found.into_values().collect(), hand_backs)
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, |name| {
        has_extension(name, EXTENSIONS) && !is_test(name) && crate::context::command::inside(name)
    });
    let names = reaching_a_payment(&project, &names);
    let (findings, hand_backs) = with_project(|loaded| check(loaded, &project, &names));
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
