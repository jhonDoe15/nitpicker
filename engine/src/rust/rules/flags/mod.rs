//! A `bool` parameter that only picks what a function does, on a function whose calls all write `true` or `false`,
//! and both of them (#5061). Calls are matched by name, so any other mention of the name keeps the rule silent.
//! Whether a caller does is known after every file was read, so the rule collects per file and reports at the end.
mod mentions;
#[cfg(test)]
mod tests;
mod usage;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, Project};
use crate::rust::rules::support::{View, in_test};
use mentions::Mention;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

const RULE: &str = "no-boolean-flag-parameter";

/// A flag of a function, reported when every call writes it out and both values occur.
struct Flag {
    name: String,
    position: usize,
    homes: BTreeSet<String>,
    finding: Finding,
}

#[derive(Default)]
struct Seen {
    flags: Vec<Flag>,
    /// How many free functions carry each name: a name two of them carry says nothing about which one is called.
    declared: BTreeMap<String, usize>,
    written: BTreeSet<(String, usize, String, Option<String>)>,
    /// Names mentioned in a way the rule cannot follow, and names imported from a module.
    escaped: BTreeSet<String>,
    imported: BTreeSet<(String, String)>,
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
                "function_signature_item" if usage::is_free(&view, node) => {
                    if let Some(name) = view.field(node, "name") {
                        *here.declared.entry(view.text(name).to_string()).or_default() += 1;
                    }
                }
                "call_expression" => here.called(&view, node),
                "identifier" => match mentions::mention(&view, node) {
                    Mention::Read => {}
                    Mention::Import(module) => {
                        _ = here.imported.insert((view.text(node).to_string(), module.to_string()));
                    }
                    Mention::Escapes => _ = here.escaped.insert(view.text(node).to_string()),
                },
                _ => {}
            }
        }
        let mut seen = self.0.lock().expect("lock");
        seen.flags.append(&mut here.flags);
        seen.written.append(&mut here.written);
        seen.computed.append(&mut here.computed);
        seen.escaped.append(&mut here.escaped);
        seen.imported.append(&mut here.imported);
        for (name, count) in here.declared {
            *seen.declared.entry(name).or_default() += count;
        }
    }

    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let mut seen = std::mem::take(&mut *self.0.lock().expect("lock"));
        seen.flags.sort_by(|left, right| {
            (&left.finding.file, left.finding.line).cmp(&(&right.finding.file, right.finding.line))
        });
        let flags = std::mem::take(&mut seen.flags);
        let reported = flags.into_iter().filter(|flag| seen.reports(flag));
        out.extend(reported.map(|flag| flag.finding));
    }
}

impl Seen {
    fn called(&mut self, view: &View, call: u32) {
        for given in usage::given(view, call) {
            match given.literal {
                None => _ = self.computed.insert((given.name, given.position)),
                Some(value) if !in_test(view, call) => {
                    _ = self.written.insert((given.name, given.position, value, given.through));
                }
                Some(_) => {}
            }
        }
    }

    fn reports(&self, flag: &Flag) -> bool {
        let here = |through: &Option<String>| through.as_ref().is_none_or(|module| flag.homes.contains(module));
        let written = |value: &str| {
            self.written.iter().any(|(name, position, written, through)| {
                *name == flag.name && *position == flag.position && written == value && here(through)
            })
        };
        let elsewhere = self
            .imported
            .iter()
            .any(|(name, module)| *name == flag.name && !flag.homes.contains(module));
        self.declared.get(&flag.name) == Some(&1)
            && !self.escaped.contains(&flag.name)
            && !elsewhere
            && !self.computed.contains(&(flag.name.clone(), flag.position))
            && written("true")
            && written("false")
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
                homes: mentions::homes(view, function),
                finding,
            }
        })
        .collect()
}
