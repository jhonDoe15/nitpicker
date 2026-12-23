use super::facts::{Check, Group, Leave, Method, Open, Origin, Owner, Read, Value, Write};
use super::steps::{Body, Declared, Step};
use std::collections::{BTreeMap, BTreeSet};

const MOST_PATHS: usize = 256;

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
    done: BTreeSet<usize>,
    checks: BTreeSet<Check>,
    written: BTreeSet<String>,
}

impl Path {
    fn throwing(&self) -> Path {
        Path { flow: Flow::Throw, ..self.clone() }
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
            self.writes.push(Write { field, method, line, value, other_instance, checks, later_checks });
        }
        index
    }

    fn bounded(&mut self, mut paths: Vec<Path>) -> Vec<Path> {
        paths.sort_unstable();
        paths.dedup_by(|next, kept| {
            let same = next.flow == kept.flow
                && next.segment == kept.segment
                && next.done == kept.done
                && next.written == kept.written;
            if same {
                kept.checks.retain(|check| next.checks.contains(check));
            }
            same
        });
        if paths.len() > MOST_PATHS {
            self.overflow = true;
            paths.truncate(MOST_PATHS);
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
            Step::Write { field, line, value, other_instance } => {
                let index = self.write(field, *line, value, *other_instance);
                for path in &mut paths {
                    let held = self.before.entry(index).or_insert_with(|| path.checks.clone());
                    held.retain(|check| path.checks.contains(check));
                    path.checks.retain(|check| !about(check, field));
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
                }
                let rejected: Vec<Path> = paths.iter().map(|path| path.throwing()).collect();
                paths.extend(rejected);
            }
            Step::Assume(checks) => paths.iter_mut().for_each(|path| path.checks.extend(checks.iter().cloned())),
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
            Step::Loop(body) => {
                let mut out = paths.clone();
                let mut entering = paths;
                for _ in 0..2 {
                    entering = resume(self.all(body, entering), Flow::Continue);
                    out.extend(entering.clone());
                    entering.retain(|path| path.flow == Flow::On);
                }
                return resume(self.bounded(out), Flow::Break);
            }
            Step::Try { body, handlers, last } => return self.attempt(body, handlers, last, paths),
            Step::Return => paths.iter_mut().for_each(|path| path.flow = Flow::Return),
            Step::Throw => paths.iter_mut().for_each(|path| path.flow = Flow::Throw),
            Step::Break => paths.iter_mut().for_each(|path| path.flow = Flow::Break),
            Step::Continue => paths.iter_mut().for_each(|path| path.flow = Flow::Continue),
        }
        paths
    }

    fn attempt(&mut self, body: &[Step], handlers: &[Vec<Step>], last: &[Step], paths: Vec<Path>) -> Vec<Path> {
        let entry = paths.clone();
        let mut out = self.all(body, paths);
        if !handlers.is_empty() {
            let (mut thrown, rest): (Vec<Path>, Vec<Path>) =
                out.into_iter().partition(|path| path.flow == Flow::Throw);
            thrown.extend(entry.iter().map(Path::throwing));
            out = rest;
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

fn about(check: &Check, field: &str) -> bool {
    let names = |value: &Value| matches!(value, Value::Derived { from: Origin::Field(name), .. } if name == field);
    names(&check.subject) || check.other.as_ref().is_some_and(names)
}

fn resume(mut paths: Vec<Path>, from: Flow) -> Vec<Path> {
    for path in paths.iter_mut().filter(|path| path.flow == from) {
        path.flow = Flow::On;
    }
    paths
}

fn method(body: &Body, walk: &mut Walk) -> Method {
    let start = Path {
        flow: Flow::On,
        segment: BTreeMap::new(),
        done: BTreeSet::new(),
        checks: BTreeSet::new(),
        written: BTreeSet::new(),
    };
    let first = walk.writes.len();
    let ends = walk.all(&body.steps, vec![start]);
    for path in &ends {
        walk.leave(path, if path.flow == Flow::Throw { Leave::Throw } else { Leave::Return });
    }
    for index in first..walk.writes.len() {
        let mut holding = ends.iter().filter(|path| path.flow != Flow::Throw && path.done.contains(&index));
        let after = holding.next().map(|path| path.checks.clone()).unwrap_or_default();
        let after = holding.fold(after, |all, path| all.intersection(&path.checks).cloned().collect());
        let before = walk.before.remove(&index).unwrap_or_default();
        walk.writes[index].later_checks = after.difference(&before).cloned().collect();
        walk.writes[index].checks = before.into_iter().collect();
    }
    Method {
        name: body.name.clone(),
        line: body.line,
        construction: body.construction,
        deferred: body.deferred,
        parameters: body.parameters,
        always_throws: !ends.is_empty() && ends.iter().all(|path| path.flow == Flow::Throw),
        reads: std::mem::take(&mut walk.reads)
            .into_iter()
            .map(|(field, before_write)| Read { field, before_write })
            .collect(),
        calls: std::mem::take(&mut walk.calls).into_iter().collect(),
        groups: std::mem::take(&mut walk.groups).into_iter().collect(),
    }
}

pub fn owner(declared: Declared) -> Owner {
    let Declared { name, kind, line, extends, mut fields, bodies } = declared;
    let mut walk = Walk::default();
    let mut methods = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        walk.method = index;
        walk.seen.clear();
        walk.overflow = false;
        walk.before.clear();
        let first = walk.writes.len();
        methods.push(method(body, &mut walk));
        if walk.overflow {
            for write in &walk.writes[first..] {
                for field in fields.iter_mut().filter(|field| field.name == write.field) {
                    field.open.get_or_insert(Open::TooManyPaths);
                }
            }
        }
    }
    Owner { name, kind, line, extends, fields, methods, writes: walk.writes }
}
