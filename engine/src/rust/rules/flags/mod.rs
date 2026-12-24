//! A `bool` parameter that only picks what a function does, on a function whose callers all write `true` or `false`, and both of them (#5061).
//! Whether a caller does is known after every file was read, so the rule collects per file and reports at the end.
#[cfg(test)]
mod tests;
mod usage;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, Project};
use crate::rust::rules::support::{View, in_test};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

const RULE: &str = "no-boolean-flag-parameter";

/// A flag of a function, reported when every call writes it out and both values occur.
struct Flag {
    name: String,
    position: usize,
    finding: Finding,
}

#[derive(Default)]
struct Seen {
    flags: Vec<Flag>,
    /// How many free functions carry each name: a name two of them carry says nothing about which one is called.
    declared: BTreeMap<String, usize>,
    written: BTreeSet<(String, usize, String)>,
    /// The places where some call gives a value it computed, which is then data and not a mode.
    computed: BTreeSet<(String, usize)>,
}

#[derive(Default)]
pub struct BooleanFlagParameter(Mutex<Seen>);

impl FileRule for BooleanFlagParameter {
    fn id(&self) -> &'static str {
        RULE
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let view = View::of(file);
        let mut here = Seen::default();
        for node in view.all() {
            match view.kind(node) {
                "function_item" if usage::is_free(&view, node) => {
                    let Some(name) = view.field(node, "name").map(|name| view.text(name)) else {
                        continue;
                    };
                    *here.declared.entry(name.to_string()).or_default() += 1;
                    if !in_test(&view, node) {
                        here.flags.extend(flags(&view, node, name));
                    }
                }
                "call_expression" => {
                    for (name, position, literal) in usage::given(&view, node) {
                        match literal {
                            None => _ = here.computed.insert((name, position)),
                            Some(value) if !in_test(&view, node) => _ = here.written.insert((name, position, value)),
                            Some(_) => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let mut seen = self.0.lock().expect("lock");
        seen.flags.append(&mut here.flags);
        seen.written.append(&mut here.written);
        seen.computed.append(&mut here.computed);
        for (name, count) in here.declared {
            *seen.declared.entry(name).or_default() += count;
        }
    }

    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let mut seen = std::mem::take(&mut *self.0.lock().expect("lock"));
        seen.flags.sort_by(|left, right| {
            (&left.finding.file, left.finding.line).cmp(&(&right.finding.file, right.finding.line))
        });
        let alone = |name: &str| seen.declared.get(name) == Some(&1);
        let called = seen.flags.into_iter().filter(|flag| {
            let written = |value: &str| {
                seen.written
                    .contains(&(flag.name.clone(), flag.position, value.to_string()))
            };
            let computed = seen.computed.contains(&(flag.name.clone(), flag.position));
            alone(&flag.name) && written("true") && written("false") && !computed
        });
        out.extend(called.map(|flag| flag.finding));
    }
}

fn flags(view: &View, function: u32, name: &str) -> Vec<Flag> {
    usage::flag_parameters(view, function, name)
        .into_iter()
        .map(|(position, parameter, at)| {
            let (line, column) = view.place(&view.file.text, view.nodes[at as usize].start);
            let message = format!(
                "`{parameter}` is a boolean flag: a call such as `{name}(.., true)` does not say what it switches. \
                 Split `{name}` in two, one for each value, or take an enum."
            );
            let finding = Finding {
                file: view.file.path.clone(),
                line,
                column,
                rule: RULE.to_string(),
                message,
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            };
            Flag {
                name: name.to_string(),
                position,
                finding,
            }
        })
        .collect()
}
