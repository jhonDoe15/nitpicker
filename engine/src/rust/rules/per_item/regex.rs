use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::graph::{Facts, Graph, Site, called, called_from_loops, holder};
use crate::rust::rules::per_item::{per_item, production};
use crate::rust::rules::support::{View, arguments, outer_function};

pub const ID: &str = "no-regex-compiled-per-call";
const COMPILES: &[&str] = &[
    "regex::Regex::new",
    "regex::bytes::Regex::new",
    "regex::RegexSet::new",
    "regex::bytes::RegexSet::new",
    "scraper::Selector::parse",
    "scraper::selector::Selector::parse",
];
const ONCE: &[&str] = &["LazyLock", "OnceLock", "Lazy", "OnceCell", "get_or_init", "get_or_insert_with", "lazy_static"];
const SETUP: &[&str] = &["main", "new", "default", "build", "init", "setup", "from_config"];

#[derive(Default)]
pub struct RegexPerCall(Graph);

fn literal(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "string_literal" | "raw_string_literal" => true,
        "reference_expression" | "array_expression" => view.children(node).iter().all(|inner| literal(view, *inner)),
        _ => false,
    }
}

fn once(view: &View, call: u32) -> bool {
    let mut at = view.parent(call);
    while let Some(outer) = at {
        match view.kind(outer) {
            "const_item" | "static_item" => return true,
            "call_expression" | "macro_invocation" => {
                let head = view.field(outer, "function").or_else(|| view.field(outer, "macro"));
                if head.is_some_and(|head| ONCE.iter().any(|name| view.text(head).contains(name))) {
                    return true;
                }
            }
            _ => {}
        }
        at = view.parent(outer);
    }
    false
}

fn keeps(view: &View, function: u32) -> bool {
    let name = view.field(function, "name").map_or("", |name| view.text(name));
    let setup = SETUP.contains(&name) || name.starts_with("init_");
    let returns = view.field(function, "return_type").map_or("", |written| view.text(written));
    setup || ["Regex", "Selector", "Self"].iter().any(|kept| returns.contains(kept))
}

impl crate::engine::FileRule for RegexPerCall {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let view = View::of(file);
        let mut facts = Facts::default();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if !production(&view, call) {
                continue;
            }
            let Some(target) = called(&view, call) else { continue };
            if COMPILES.contains(&target.as_str()) {
                let constant = arguments(&view, call).first().is_some_and(|first| literal(&view, *first));
                let kept = outer_function(&view, call).is_none_or(|function| keeps(&view, function));
                if constant && !kept && !once(&view, call) && per_item(&view, call).is_none() {
                    if let Some(function) = holder(&view, call) {
                        facts.marked.push((function, Site::of(&view, call)));
                    }
                }
                continue;
            }
            if let Some(function) = holder(&view, call) {
                facts.calls.push((function, target.clone()));
            }
            if per_item(&view, call).is_some() && !once(&view, call) {
                facts.in_loops.push((target, Site::of(&view, call)));
            }
        }
        self.0.add(&file.path, facts);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.take();
        let looped = called_from_loops(&files);
        for (file, facts) in &files {
            for (function, site) in &facts.marked {
                let Some((from, call)) = looped.get(function) else { continue };
                let from = std::path::Path::new(from).file_name();
                let name = from.map_or_else(Default::default, |name| name.to_string_lossy());
                let message = format!(
                    "`{}` compiles a constant pattern on every call, and `{}` calls it in a loop ({name}:{}): \
                     compile it once in a `static` `LazyLock`.",
                    site.text, call.text, call.line
                );
                out.push(Finding { rule: ID.to_string(), ..super::io::finding(file, site, message) });
            }
        }
    }
}
