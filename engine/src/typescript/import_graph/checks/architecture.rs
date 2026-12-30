//! The findings of the dependency rules, one for each violation that starts in the project.
use crate::engine::collation::locale_compare;
use crate::project::identity::Occurrences;
use crate::project::rows::{Classification, Row};
use crate::typescript::import_graph::checks::view::is_type_only;
use crate::typescript::import_graph::config::rules::RuleSet;
use crate::typescript::import_graph::rules::{Reported, Violation};
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::prefix_alternatives;
use regex::Regex;
use std::collections::{HashMap, HashSet, VecDeque};

const REACH_THROUGH_SHARED: &str = "domain-does-not-reach-io-through-shared";

/// `path.posix.normalize(path)`, without the `./` it may start with.
fn displayed(path: &str) -> String {
    let path = path.replace('\\', "/");
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            part => parts.push(part),
        }
    }
    let text = parts.join("/");
    let end = if path.ends_with('/') && !text.is_empty() {
        "/"
    } else {
        ""
    };
    match (absolute, text.is_empty()) {
        (true, _) => format!("/{text}{end}"),
        (false, true) => ".".to_string(),
        (false, false) => format!("{text}{end}"),
    }
}

fn is_in_project(path: &str) -> bool {
    let bytes = path.as_bytes();
    let on_drive = bytes.first().is_some_and(u8::is_ascii_alphabetic) && bytes.get(1..3) == Some(b":/");
    !(path.starts_with("../") || path.starts_with('/') || on_drive)
}

/// The steps of the cycle, from the file of the project that comes first with all that follows it.
fn canonical(cycle: &[impl AsRef<str>]) -> Option<Vec<String>> {
    if cycle.is_empty() || cycle.iter().any(|step| step.as_ref().is_empty()) {
        return None;
    }
    let steps: Vec<String> = cycle.iter().map(|step| displayed(step.as_ref())).collect();
    let any_inside = steps.iter().any(|step| is_in_project(step));
    (0..steps.len())
        .filter(|start| !any_inside || is_in_project(&steps[*start]))
        .map(|start| [&steps[start..], &steps[..start]].concat())
        .reduce(|first, next| {
            if locale_compare(&next.join("\0"), &first.join("\0")).is_lt() {
                next
            } else {
                first
            }
        })
}

/// The way from a file of a domain to the I/O it must not reach that leads through shared code alone.
struct SharedWays<'g> {
    targets: HashMap<&'g str, Vec<&'g str>>,
    own: Regex,
}

impl<'g> SharedWays<'g> {
    fn new(modules: &[Reported<'g>], layout: &Layout) -> SharedWays<'g> {
        let roots = prefix_alternatives(&layout.source_roots);
        let targets = modules.iter().map(|module| {
            let runtime = module
                .dependencies
                .iter()
                .filter(|dependency| !is_type_only(dependency));
            (
                module.source,
                runtime.map(|dependency| dependency.resolved.as_str()).collect(),
            )
        });
        SharedWays {
            targets: targets.collect(),
            own: Regex::new(&format!(
                r"(?:^|/)(?:{roots})main/features/|(?:^|/)(?:{roots})main/composition-root(?:\.[cm]?[jt]sx?$|/)"
            ))
            .expect("the folders of features"),
        }
    }

    fn from(&self, source: &str) -> &[&'g str] {
        self.targets.get(source).map_or(&[], Vec::as_slice)
    }

    fn find(&self, from: &str, to: &str) -> Option<Vec<&'g str>> {
        let first = self
            .from(from)
            .iter()
            .filter(|step| **step != to && !self.own.is_match(step));
        let mut pending: VecDeque<Vec<&'g str>> = first.map(|step| vec![*step]).collect();
        let mut seen: HashSet<&str> = pending.iter().flatten().copied().chain([from]).collect();
        while let Some(way) = pending.pop_front() {
            let last = way.last().copied().unwrap_or_default();
            if last == to {
                return Some(way);
            }
            for step in self.from(last) {
                if seen.insert(step) {
                    pending.push_back([way.as_slice(), &[step]].concat());
                }
            }
        }
        None
    }
}

fn through(via: &[&str]) -> String {
    match via {
        [steps @ .., _] if !steps.is_empty() => {
            let steps: Vec<String> = steps.iter().map(|step| displayed(step)).collect();
            format!(" through {}", steps.join(" -> "))
        }
        _ => String::new(),
    }
}

struct Told {
    path: String,
    identity: String,
    message: String,
}

fn told(violation: &Violation, via: &[&str], context: &str) -> Result<Told, String> {
    if violation.to.is_empty() {
        return Err(format!("{context}.to must be a non-empty string"));
    }
    let steps: Option<Vec<&str>> = violation
        .cycle
        .as_ref()
        .map(|cycle| cycle.iter().map(|step| step.name).collect());
    let from = displayed(violation.from);
    if let Some(cycle) = steps.and_then(|steps| canonical(&steps)) {
        let first = &cycle[0];
        return Ok(Told {
            path: if is_in_project(first) { first.clone() } else { from },
            identity: format!("cycle:{}", cycle.join(">")),
            message: format!("Dependency cycle: {} -> {first}", cycle.join(" -> ")),
        });
    }
    if from == ".." {
        return Err(format!("{context} must stay within the analyzed snapshot"));
    }
    let to = displayed(violation.to);
    let message = if violation.kind == "module" && from == to {
        format!("{from} breaks the {} rule", violation.rule.name)
    } else {
        format!("{from} must not depend on {to}{}", through(via))
    };
    Ok(Told {
        path: from,
        identity: format!("target:{to}"),
        message,
    })
}

fn starts_in_project(violation: &Violation) -> bool {
    let steps = violation.cycle.iter().flatten();
    is_in_project(&displayed(violation.from)) || steps.map(|step| displayed(step.name)).any(|step| is_in_project(&step))
}

/// The violations as findings, in their order. `modules` are those of the report, among which a way is looked for.
pub fn findings(
    violations: &[Violation],
    rules: &RuleSet,
    (modules, layout): (&[Reported], &Layout),
) -> Result<Vec<Row>, String> {
    let named = rules.forbidden.iter().chain(&rules.required);
    let comments: HashMap<&str, &str> = named
        .filter_map(|rule| Some((rule.name.as_str(), rule.comment.as_deref()?)))
        .collect();
    let mut ways: Option<SharedWays> = None;
    let mut occurrences = Occurrences::default();
    let mut rows = Vec::new();
    for violation in violations.iter().filter(|violation| starts_in_project(violation)) {
        let rule = violation.rule.name;
        let via: Vec<&str> = if rule == REACH_THROUGH_SHARED {
            let ways = ways.get_or_insert_with(|| SharedWays::new(modules, layout));
            match ways.find(violation.from, violation.to) {
                Some(way) => way,
                None => continue,
            }
        } else {
            violation.via.iter().flatten().map(|step| step.name).collect()
        };
        let context = format!("dependency-cruiser violation {}", rows.len());
        if rule.is_empty() {
            return Err(format!("{context}.rule.name must be a non-empty string"));
        }
        let told = told(violation, &via, &context)?;
        let count = occurrences.next(&format!("{rule}\0{}\0{}", told.path, told.identity));
        let message = match comments.get(rule) {
            Some(comment) => format!("{}. {comment}", told.message),
            None => told.message,
        };
        let mut row = Row::enforceable(
            rule,
            told.path,
            format!("{}|occurrence:{count}", told.identity),
            message,
        );
        if violation.rule.severity != "error" {
            row.classification = Classification::Descriptive;
        }
        rows.push(row);
    }
    Ok(rows)
}
