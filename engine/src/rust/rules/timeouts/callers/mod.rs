mod project;

pub use project::always_limited;

use crate::rust::rules::support::{View, arguments, bound, callee, outer_function, receiver};
use crate::rust::rules::timeouts::site::in_test_code;
use std::collections::{HashMap, HashSet};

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
