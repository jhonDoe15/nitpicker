//! `run-plugin --plugin <file.wasm> --kind <kind,...> [--capture NAME] [--fresh] [--stats] <file>...`: offers the
//! plugin every node of the kinds named in each file, captured as `$NAME` when asked, and prints each report as
//! `file:line:column: NAME=value ...`; `--fresh` starts a new instance for each file. A spike for the interface;
//! rule files name plugins once the loader reads them.
use super::host::{Lines, Tree};
use super::{Instance, Plugin, Report};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Totals {
    offered: u64,
    reports: u64,
    spent: Duration,
}

fn shown(tree: &dyn Tree, lines: &Lines, report: &Report) -> String {
    let start = tree.range(report.node).map_or(0, |(start, _)| start as usize);
    let (line, column) = lines.place(tree.source(), start);
    let captures: Vec<String> = report.captures.iter().map(|(name, value)| format!(" {}={}", name.escape_debug(), value.escape_debug())).collect();
    format!("{}:{line}:{column}:{}", tree.path(), captures.concat())
}

struct Run<'p> {
    plugin: &'p Plugin,
    instance: Instance,
    capture: Option<String>,
    totals: Totals,
    host_calls: u64,
}

impl Run<'_> {
    fn renew(&mut self) -> Duration {
        let started = Instant::now();
        self.host_calls += self.instance.host_calls();
        self.instance = self.plugin.instance().unwrap_or_else(|problem| crate::cli::fail(&problem));
        started.elapsed()
    }
}

fn offer(run: &mut Run, tree: &dyn Tree, nodes: impl Iterator<Item = u32>) -> Vec<String> {
    let lines = Lines::of(tree.source());
    let mut out = Vec::new();
    let mut fuel = super::FUEL_PER_FILE;
    for node in nodes {
        let captures: Vec<(String, Vec<u32>)> = run.capture.iter().map(|name| (name.clone(), vec![node])).collect();
        let (instance, totals) = (&mut run.instance, &mut run.totals);
        let started = Instant::now();
        let found = instance.check((tree, &lines, &captures), node, &mut fuel);
        totals.spent += started.elapsed();
        totals.offered += 1;
        match found {
            Ok(reports) => {
                totals.reports += reports.len() as u64;
                out.extend(reports.iter().map(|report| shown(tree, &lines, report)));
            }
            Err(problem) => {
                out.push(format!("{}:0:0: the plugin stopped: {}", tree.path(), problem.escape_debug()));
                run.renew();
                break;
            }
        }
    }
    out
}

/// Builds the ESTree view of a TypeScript or JavaScript file as plugins see it, and hands it over with the view.
pub fn with_estree<R>(path: &str, text: &str, then: impl FnOnce(&super::typescript::Estree, &crate::typescript::rules::support::view::View) -> R) -> R {
    use crate::typescript::rules::support::{scope::Scopes, view::View};
    crate::typescript::with_parsed(path, text, |file| {
        let built = oxc_semantic::SemanticBuilder::new().with_build_nodes(true).build(file.program);
        let view = View::of(file.program, file.halves);
        let scopes = Scopes::of(&built.semantic, &view);
        let typed = !path.ends_with(".js") && !path.ends_with(".jsx") && !path.ends_with(".mjs") && !path.ends_with(".cjs");
        then(&super::typescript::Estree { view: &view, scopes: &scopes, text, path, typed }, &view)
    })
}

/// Builds the PMD-shaped tree of a Java file as plugins see it, without the project's types, and hands it over
/// with the tree; none when the grammar cannot read the file.
pub fn with_pmd<R>(path: &str, text: &str, then: impl FnOnce(&super::java::Pmd, &crate::java::pmd::tree::PmdTree) -> R) -> Option<R> {
    use crate::java::pmd::tree::PmdTree;
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java)?;
    let names = crate::java::grammar::names::escaped(text, &tree);
    let file = crate::engine::source::SourceFile { path: path.into(), text: text.to_string(), tree, names, lone_returns: Vec::new(), above: Default::default(), patterns: Default::default() };
    let index = crate::java::types::index::TypeIndex::default();
    let scope = crate::java::types::scope::FileScope::of(&file);
    let resolver = crate::java::types::scope::Resolver::new(&index, &file, &scope);
    let built = PmdTree::build(&file, file.tree.root_node(), &resolver);
    let machine = crate::java::pmd::xpath::eval::Machine::new(&built, &file, &resolver);
    Some(then(&super::java::Pmd { machine: &machine }, &built))
}

fn typescript(run: &mut Run, (path, text): (&str, &str), kinds: &[String]) -> Vec<String> {
    with_estree(path, text, |tree, view| {
        let nodes = view.nodes().filter(|node| kinds.iter().any(|kind| kind == node.kind())).map(|node| node.index);
        offer(run, tree, nodes.collect::<Vec<_>>().into_iter())
    })
}

fn java(run: &mut Run, (path, text): (&str, &str), kinds: &[String]) -> Vec<String> {
    let offered = with_pmd(path, text, |tree, built| {
        let nodes: Vec<u32> = kinds.iter().filter_map(|kind| built.named.get(kind.as_str())).flatten().copied().collect();
        offer(run, tree, nodes.into_iter())
    });
    offered.unwrap_or_else(|| vec![format!("{path}:0:0: the Java grammar cannot read the file")])
}

pub fn run_plugin(args: &[String]) {
    let mut arguments = crate::cli::Args::new("run-plugin", args);
    let (mut plugin, mut kinds, mut stats, mut fresh, mut capture, mut files) = (None, Vec::new(), false, false, None, Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--plugin" => plugin = Some(arguments.value("--plugin")),
            "--kind" => kinds.extend(arguments.value("--kind").split(',').map(str::to_string)),
            "--stats" => stats = true,
            "--fresh" => fresh = true,
            "--capture" => capture = Some(arguments.value("--capture")),
            _ => files.push(arguments.positional(argument)),
        }
    }
    let plugin = arguments.required(plugin, "--plugin");
    if kinds.is_empty() {
        crate::cli::fail("run-plugin: --kind is required");
    }
    let started = Instant::now();
    let loaded = Plugin::load(&crate::cli::args::read_bytes(&plugin)).unwrap_or_else(|problem| crate::cli::fail(&format!("{plugin}: {problem}")));
    let compiled = started.elapsed();
    let instance = loaded.instance().unwrap_or_else(|problem| crate::cli::fail(&format!("{plugin}: {problem}")));
    let ready = started.elapsed();
    let mut run = Run { plugin: &loaded, instance, capture, totals: Totals::default(), host_calls: 0 };
    let mut instances = Duration::ZERO;
    for path in &files {
        if fresh {
            instances += run.renew();
        }
        let Some(text) = crate::engine::source::read_text(std::path::Path::new(path)) else { crate::cli::fail(&format!("cannot read {path}")) };
        let is_java = path.to_ascii_lowercase().ends_with(".java");
        let lines = if is_java { java(&mut run, (path, &text), &kinds) } else { typescript(&mut run, (path, &text), &kinds) };
        lines.iter().for_each(|line| println!("{line}"));
    }
    let (totals, host_calls) = (&run.totals, run.host_calls + run.instance.host_calls());
    if stats {
        let ms = |duration: Duration| duration.as_secs_f64() * 1e3;
        eprintln!(
            "compile {:.2} ms, instances {:.2} ms, {} files, {} nodes offered, {} host calls, {} reports, {:.2} ms in the plugin",
            ms(compiled),
            ms(ready - compiled + instances),
            files.len(),
            totals.offered,
            host_calls,
            totals.reports,
            ms(totals.spent)
        );
    }
}
