mod owner;

use super::facts::{Check, Group, Leave, Step, Value, Write};
use std::collections::{BTreeMap, BTreeSet};

pub use owner::owner;

const MOST_PATHS: usize = 256;
const MOST_ROUNDS: usize = 8;
const DEEPEST_LOOP: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Flow {
    On,
    Return,
    Throw,
    Break,
    Continue,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Path {
    flow: Flow,
    segment: BTreeMap<String, usize>,
    written: BTreeSet<String>,
    done: BTreeSet<usize>,
    checks: BTreeSet<Check>,
}

impl Path {
    fn covers(&self, other: &Path) -> bool {
        self.flow == other.flow
            && self.segment == other.segment
            && self.written == other.written
            && self.checks.is_subset(&other.checks)
    }

    fn throwing(&self) -> Path {
        Path {
            flow: Flow::Throw,
            ..self.clone()
        }
    }
}

#[derive(Default)]
struct Walk {
    writes: Vec<Write>,
    seen: BTreeMap<(String, usize, String), usize>,
    groups: BTreeSet<Group>,
    reads: BTreeMap<String, bool>,
    calls: BTreeSet<String>,
    overflow: bool,
    before: BTreeMap<usize, BTreeSet<Check>>,
    method: usize,
    fields: Vec<String>,
    callees: BTreeMap<String, BTreeSet<String>>,
    loops: usize,
}

impl Walk {
    fn leave(&mut self, path: &Path, leave: Leave) {
        if !path.segment.is_empty() {
            let mut writes: Vec<usize> = path.segment.values().copied().collect();
            writes.sort_unstable();
            self.groups.insert(Group { leave, writes });
        }
    }

    fn write(&mut self, field: &str, line: usize, value: &Value, other_instance: bool) -> usize {
        let key = (field.to_string(), line, format!("{value:?}{other_instance}"));
        let next = self.writes.len();
        let index = *self.seen.entry(key).or_insert(next);
        if index == next {
            let (field, value) = (field.to_string(), value.clone());
            let (method, checks, later_checks) = (self.method, Vec::new(), Vec::new());
            self.writes.push(Write {
                field,
                method,
                line,
                value,
                other_instance,
                checks,
                later_checks,
            });
        }
        index
    }

    fn bounded(&mut self, mut paths: Vec<Path>) -> Vec<Path> {
        paths.sort_unstable();
        paths.dedup_by(|next, kept| {
            let same = next.flow == kept.flow && next.segment == kept.segment && next.written == kept.written;
            if same {
                kept.done.append(&mut next.done);
                kept.checks.retain(|check| next.checks.contains(check));
            }
            same
        });
        self.overflow |= paths.len() > MOST_PATHS;
        if self.overflow {
            paths.dedup_by(|next, kept| {
                let same = next.flow == kept.flow;
                if same {
                    kept.done.append(&mut next.done);
                    kept.checks.retain(|check| next.checks.contains(check));
                    kept.written.retain(|field| next.written.contains(field));
                    kept.segment.clear();
                }
                same
            });
        }
        paths
    }

    fn all(&mut self, steps: &[Step], mut paths: Vec<Path>) -> Vec<Path> {
        for step in steps {
            let (on, mut stopped): (Vec<Path>, Vec<Path>) = paths.into_iter().partition(|path| path.flow == Flow::On);
            stopped.extend(self.one(step, on));
            paths = self.bounded(stopped);
        }
        paths
    }

    fn one(&mut self, step: &Step, mut paths: Vec<Path>) -> Vec<Path> {
        if paths.is_empty() {
            return paths;
        }
        match step {
            Step::Write {
                field,
                line,
                value,
                other_instance,
            } => {
                let index = self.write(field, *line, value, *other_instance);
                for path in &mut paths {
                    let held = self.before.entry(index).or_insert_with(|| path.checks.clone());
                    held.retain(|check| path.checks.contains(check));
                    path.checks.retain(|check| !check.mentions(field));
                    path.segment.insert(field.clone(), index);
                    path.done.insert(index);
                    path.written.insert(field.clone());
                }
            }
            Step::Read(field) => {
                let early = paths.iter().any(|path| !path.written.contains(field));
                *self.reads.entry(field.clone()).or_default() |= early;
            }
            Step::Call { own, may_throw } => {
                self.calls.extend(own.clone());
                if let Some(own) = own {
                    let changed = self.callees.get(own).map_or(&self.fields[..], |_| &[]);
                    let mut stale: Vec<&String> = changed.iter().collect();
                    stale.extend(self.callees.get(own).into_iter().flatten());
                    for path in &mut paths {
                        path.checks
                            .retain(|check| !stale.iter().any(|field| check.mentions(field)));
                    }
                }
                if *may_throw {
                    for path in &paths {
                        self.leave(path, Leave::Call);
                    }
                    let thrown: Vec<Path> = paths.iter().map(|path| path.throwing()).collect();
                    paths.extend(thrown);
                }
            }
            Step::Suspend => {
                for path in &mut paths {
                    self.leave(path, Leave::Suspend);
                    path.segment.clear();
                    path.checks
                        .retain(|check| !self.fields.iter().any(|field| check.mentions(field)));
                }
                let rejected: Vec<Path> = paths.iter().map(|path| path.throwing()).collect();
                paths.extend(rejected);
            }
            Step::Forget(name) => paths
                .iter_mut()
                .for_each(|path| path.checks.retain(|check| !check.mentions(name))),
            Step::Assume(checks) => paths
                .iter_mut()
                .for_each(|path| path.checks.extend(checks.iter().cloned())),
            Step::Branch(then, otherwise) => {
                let mut out = self.all(then, paths.clone());
                out.extend(self.all(otherwise, paths));
                return out;
            }
            Step::Choice(arms) => {
                let mut out = Vec::new();
                for arm in arms {
                    out.extend(self.all(arm, paths.clone()));
                }
                return resume(out, Flow::Break);
            }
            Step::Loop(body) => return self.repeat(body, paths),
            Step::Try { body, handlers, last } => return self.attempt(body, handlers, last, paths),
            Step::Return => paths.iter_mut().for_each(|path| path.flow = Flow::Return),
            Step::Throw => paths.iter_mut().for_each(|path| path.flow = Flow::Throw),
            Step::Break => paths.iter_mut().for_each(|path| path.flow = Flow::Break),
            Step::Continue => paths.iter_mut().for_each(|path| path.flow = Flow::Continue),
        }
        paths
    }

    fn repeat(&mut self, body: &[Step], paths: Vec<Path>) -> Vec<Path> {
        self.loops += 1;
        let rounds = if self.loops > DEEPEST_LOOP { 1 } else { MOST_ROUNDS };
        let mut out = paths.clone();
        let mut entering = paths;
        for round in 1.. {
            let left = resume(self.all(body, entering), Flow::Continue);
            let fresh = |path: &&Path| path.flow == Flow::On && !out.iter().any(|known| known.covers(path));
            entering = left.iter().filter(fresh).cloned().collect();
            out.extend(left);
            out = self.bounded(out);
            if entering.is_empty() || self.overflow {
                break;
            }
            if round == rounds {
                self.overflow = true;
                break;
            }
        }
        self.loops -= 1;
        resume(out, Flow::Break)
    }

    fn attempt(&mut self, body: &[Step], handlers: &[Vec<Step>], last: &[Step], paths: Vec<Path>) -> Vec<Path> {
        let entry = paths.clone();
        let mut out = self.all(body, paths);
        if !handlers.is_empty() {
            let (mut thrown, rest): (Vec<Path>, Vec<Path>) = out.into_iter().partition(|path| path.flow == Flow::Throw);
            out = rest;
            out.extend(thrown.iter().cloned());
            thrown.extend(entry.iter().map(Path::throwing));
            for handler in handlers {
                let caught = resume(thrown.clone(), Flow::Throw);
                out.extend(self.all(handler, caught));
            }
        }
        if last.is_empty() {
            return out;
        }
        let mut after = Vec::new();
        for path in out {
            let flow = path.flow;
            let entered = vec![Path { flow: Flow::On, ..path }];
            after.extend(self.all(last, entered).into_iter().map(|mut left| {
                if left.flow == Flow::On {
                    left.flow = flow;
                }
                left
            }));
        }
        after
    }
}

fn resume(mut paths: Vec<Path>, from: Flow) -> Vec<Path> {
    for path in paths.iter_mut().filter(|path| path.flow == from) {
        path.flow = Flow::On;
    }
    paths
}
