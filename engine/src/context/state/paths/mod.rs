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

    fn wrote(&mut self, field: &str, index: usize) {
        self.checks.retain(|check| !check.mentions(field));
        self.segment.insert(field.to_string(), index);
        self.done.insert(index);
        self.written.insert(field.to_string());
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
                    path.wrote(field, index);
                }
                paths
            }
            Step::Read(field) => {
                let early = paths.iter().any(|path| !path.written.contains(field));
                *self.reads.entry(field.clone()).or_default() |= early;
                paths
            }
            Step::Call { own, may_throw } => self.call(own.as_deref(), *may_throw, paths),
            Step::Suspend => self.suspend(paths),
            Step::Forget(name) => {
                forget(&mut paths, &[name]);
                paths
            }
            Step::Assume(checks) => {
                for path in &mut paths {
                    path.checks.extend(checks.iter().cloned());
                }
                paths
            }
            Step::Branch(then, otherwise) => {
                let mut out = self.all(then, paths.clone());
                out.extend(self.all(otherwise, paths));
                out
            }
            Step::Choice(arms) => {
                let out = arms.iter().flat_map(|arm| self.all(arm, paths.clone())).collect();
                resume(out, Flow::Break)
            }
            Step::Loop(body) => self.repeat(body, paths),
            Step::Try { body, handlers, last } => self.attempt(body, handlers, last, paths),
            Step::Return => stopped(paths, Flow::Return),
            Step::Throw => stopped(paths, Flow::Throw),
            Step::Break => stopped(paths, Flow::Break),
            Step::Continue => stopped(paths, Flow::Continue),
        }
    }

    /// A call of the owner's own method can change what that method writes, one of an unknown method every field.
    fn call(&mut self, own: Option<&str>, may_throw: bool, mut paths: Vec<Path>) -> Vec<Path> {
        if let Some(own) = own {
            self.calls.insert(own.to_string());
            let stale: Vec<&String> = match self.callees.get(own) {
                Some(changed) => changed.iter().collect(),
                None => self.fields.iter().collect(),
            };
            forget(&mut paths, &stale);
        }
        if may_throw {
            for path in &paths {
                self.leave(path, Leave::Call);
            }
            let thrown: Vec<Path> = paths.iter().map(Path::throwing).collect();
            paths.extend(thrown);
        }
        paths
    }

    fn suspend(&mut self, mut paths: Vec<Path>) -> Vec<Path> {
        for path in &mut paths {
            self.leave(path, Leave::Suspend);
            path.segment.clear();
        }
        forget(&mut paths, &self.fields.iter().collect::<Vec<_>>());
        let rejected: Vec<Path> = paths.iter().map(Path::throwing).collect();
        paths.extend(rejected);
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

fn stopped(mut paths: Vec<Path>, flow: Flow) -> Vec<Path> {
    for path in &mut paths {
        path.flow = flow;
    }
    paths
}

/// Drops the checks that mention a changed field.
fn forget(paths: &mut [Path], changed: &[&String]) {
    for path in paths {
        path.checks
            .retain(|check| !changed.iter().any(|field| check.mentions(field)));
    }
}
