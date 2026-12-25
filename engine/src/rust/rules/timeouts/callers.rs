use super::site::in_test_code;
use crate::rust::rules::support::{View, arguments, bound, callee, outer_function, receiver};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash)]
enum Form {
    Path(Option<String>),
    Method(Option<String>),
    Named(Option<String>),
}

#[derive(PartialEq, Eq, Hash)]
struct Call {
    caller: Option<u32>,
    name: String,
    form: Form,
    given: usize,
    limited: bool,
}

struct Function {
    node: u32,
    name: String,
    owner: Option<String>,
    on_self: bool,
    takes: usize,
}

#[derive(Default)]
pub struct Calls {
    functions: Vec<Function>,
    calls: HashSet<Call>,
}

fn last(path: &str) -> &str {
    let whole = path.split('<').next().unwrap_or(path).trim_end_matches("::");
    whole.rsplit("::").next().unwrap_or(whole).trim()
}

fn owner(view: &View, item: u32) -> Option<String> {
    let outer = view.parent(item).and_then(|list| view.parent(list))?;
    let named = match view.kind(outer) {
        "impl_item" => "type",
        "trait_item" => "name",
        _ => return None,
    };
    view.field(outer, named).map(|name| last(view.text(name)).to_string())
}

fn function(view: &View, item: u32) -> Option<Function> {
    let list = view.field(item, "parameters")?;
    let count = |kind: &str| {
        view.children(list)
            .iter()
            .filter(|one| view.kind(**one) == kind)
            .count()
    };
    Some(Function {
        node: item,
        name: view.text(view.field(item, "name")?).to_string(),
        owner: owner(view, item),
        on_self: count("self_parameter") > 0,
        takes: count("parameter"),
    })
}

fn bound_names(view: &View) -> HashSet<String> {
    view.all()
        .filter_map(|node| view.field(node, "pattern"))
        .flat_map(|pattern| bound(view, pattern))
        .collect()
}

struct Reader<'v, 'f> {
    view: &'v View<'f>,
    covered: &'v HashSet<u32>,
    owners: HashMap<u32, Option<String>>,
    locals: HashSet<String>,
}

impl Reader<'_, '_> {
    fn place(&self, caller: Option<u32>, path: u32) -> Option<String> {
        let place = before(self.view, path)?;
        if place == "Self" {
            self.owners.get(&caller?)?.clone()
        } else {
            Some(place.to_string())
        }
    }

    fn form(&self, caller: Option<u32>, call: u32) -> Option<Form> {
        if let Some(on) = receiver(self.view, call) {
            let own = caller
                .filter(|_| self.view.text(on) == "self")
                .and_then(|caller| self.owners.get(&caller));
            return Some(Form::Method(own.cloned().flatten()));
        }
        Some(Form::Path(self.place(caller, self.view.field(call, "function")?)))
    }

    fn read(&self, call: u32, caller: Option<u32>, calls: &mut HashSet<Call>) {
        let given = arguments(self.view, call);
        let named = callee(self.view, call).zip(self.form(caller, call));
        calls.extend(named.map(|(name, form)| {
            let limited = self.covered.contains(&call);
            Call {
                caller,
                name: name.to_string(),
                form,
                given: given.len(),
                limited,
            }
        }));
        for path in given
            .into_iter()
            .filter(|one| matches!(self.view.kind(*one), "identifier" | "scoped_identifier"))
        {
            let name = last(self.view.text(path));
            if self.view.kind(path) == "scoped_identifier" || !self.locals.contains(name) {
                let (form, limited) = (Form::Named(self.place(caller, path)), self.covered.contains(&path));
                calls.insert(Call {
                    caller,
                    name: name.to_string(),
                    form,
                    given: 0,
                    limited,
                });
            }
        }
    }
}

fn before<'f>(view: &View<'f>, path: u32) -> Option<&'f str> {
    let (outer, _) = view.text(path).split("::<").next()?.rsplit_once("::")?;
    Some(last(outer))
}

impl Calls {
    pub fn of(view: &View, covered: &HashSet<u32>) -> Calls {
        let items = view.all().filter(|node| view.kind(*node) == "function_item");
        let (tests, items): (Vec<u32>, Vec<u32>) = items.partition(|item| in_test_code(view, *item));
        let tests: HashSet<u32> = tests.into_iter().collect();
        let functions: Vec<Function> = items.into_iter().filter_map(|item| function(view, item)).collect();
        let owners = functions.iter().map(|one| (one.node, one.owner.clone())).collect();
        let reader = Reader {
            view,
            covered,
            owners,
            locals: bound_names(view),
        };
        let mut calls = HashSet::new();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            let caller = outer_function(view, call);
            if caller.map_or_else(|| !in_test_code(view, call), |caller| !tests.contains(&caller)) {
                reader.read(call, caller, &mut calls);
            }
        }
        Calls { functions, calls }
    }
}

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
