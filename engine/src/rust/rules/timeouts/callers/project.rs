use super::{Call, Calls, Form, Function};
use std::collections::{BTreeMap, HashMap, HashSet};

fn module(file: &str) -> &str {
    let mut parts = file.trim_end_matches(".rs").rsplit(['/', '\\']);
    let own = parts.next().unwrap_or_default();
    if own == "mod" {
        parts.next().unwrap_or_default()
    } else {
        own
    }
}

struct Known<'p> {
    file: &'p str,
    function: &'p Function,
}

fn may_run(call: &Call, one: &Function) -> bool {
    let whole = one.takes + usize::from(one.on_self);
    match &call.form {
        Form::Method(_) => one.on_self && call.given == one.takes,
        Form::Path(Some(place)) if one.owner.is_some() => one.owner.as_ref() == Some(place) && call.given == whole,
        Form::Path(place) => one.owner.is_none() && call.given == whole && !starts_a_type(place.as_deref()),
        Form::Named(Some(place)) if one.owner.is_some() => one.owner.as_ref() == Some(place),
        Form::Named(place) => one.owner.is_none() && !starts_a_type(place.as_deref()),
    }
}

fn starts_a_type(place: Option<&str>) -> bool {
    place.is_some_and(|place| place.starts_with(char::is_uppercase))
}

fn closest(call: &Call, file: &str, one: &Known) -> bool {
    match &call.form {
        Form::Method(owner) => owner.is_some() && *owner == one.function.owner,
        Form::Path(Some(place)) | Form::Named(Some(place)) => place == module(one.file),
        Form::Path(None) | Form::Named(None) => one.file == file,
    }
}

struct Project<'p> {
    known: Vec<Known<'p>>,
    named: HashMap<&'p str, Vec<usize>>,
    shared: HashMap<(&'p str, Form, usize, &'p str), usize>,
    along: HashMap<usize, Vec<usize>>,
    next: usize,
}

impl<'p> Project<'p> {
    fn of(files: &'p BTreeMap<String, Calls>) -> Project<'p> {
        let each = files
            .iter()
            .flat_map(|(file, calls)| calls.functions.iter().map(move |one| (file.as_str(), one)));
        let known: Vec<Known> = each.map(|(file, function)| Known { file, function }).collect();
        let mut named: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, one) in known.iter().enumerate() {
            named.entry(&one.function.name).or_default().push(at);
        }
        let next = known.len();
        Project {
            known,
            named,
            shared: HashMap::new(),
            along: HashMap::new(),
            next,
        }
    }

    fn group(&mut self, call: &'p Call, file: &'p str) -> Option<usize> {
        let method = matches!(call.form, Form::Method(_));
        let key = |form: Form| (call.name.as_str(), form, call.given, if method { "" } else { file });
        if let Some(group) = self.shared.get(&key(call.form.clone())) {
            return Some(*group);
        }
        let same = self.named.get(call.name.as_str())?;
        let all: Vec<usize> = same
            .iter()
            .copied()
            .filter(|at| may_run(call, self.known[*at].function))
            .collect();
        let near: Vec<usize> = all
            .iter()
            .copied()
            .filter(|at| closest(call, file, &self.known[*at]))
            .collect();
        let any = key(Form::Method(None));
        let group = match self.shared.get(&any).filter(|_| method && near.is_empty()) {
            Some(group) => *group,
            None => {
                self.next += 1;
                self.shared
                    .extend((method && near.is_empty()).then_some((any, self.next - 1)));
                self.along
                    .insert(self.next - 1, if near.is_empty() { all } else { near });
                self.next - 1
            }
        };
        self.shared.insert(key(call.form.clone()), group);
        Some(group)
    }
}

fn spread(from: Vec<usize>, along: &HashMap<usize, Vec<usize>>) -> HashSet<usize> {
    let (mut open, mut found) = (from, HashSet::new());
    while let Some(at) = open.pop() {
        if found.insert(at) {
            open.extend(along.get(&at).into_iter().flatten());
        }
    }
    found
}

pub fn always_limited(files: &BTreeMap<String, Calls>) -> HashSet<(&str, u32)> {
    let mut project = Project::of(files);
    let own = project.known.len();
    let places: HashMap<(&str, u32), usize> = project
        .known
        .iter()
        .enumerate()
        .map(|(at, one)| ((one.file, one.function.node), at))
        .collect();
    let (mut limited, mut free) = (Vec::new(), Vec::new());
    for (file, calls) in files {
        for call in &calls.calls {
            let caller = call.caller.and_then(|node| places.get(&(file.as_str(), node)).copied());
            let Some(group) = project.group(call, file) else {
                continue;
            };
            match caller {
                _ if call.limited => limited.push(group),
                Some(caller) => project.along.entry(caller).or_default().push(group),
                None => free.push(group),
            }
        }
    }
    let called: HashSet<usize> = (own..project.next)
        .flat_map(|group| &project.along[&group])
        .copied()
        .collect();
    free.extend((0..own).filter(|at| !called.contains(at)));
    let (limited, free) = (spread(limited, &project.along), spread(free, &project.along));
    let always = limited.difference(&free).filter(|at| **at < own);
    always
        .map(|at| (project.known[*at].file, project.known[*at].function.node))
        .collect()
}
