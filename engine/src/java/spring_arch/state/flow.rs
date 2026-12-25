//! `state/flow/Flow.java`, `MethodFlow.java` and `Aliases.java`: the value the frame analysis tracks for each slot
//! (what request data it carries, `taint`, and what object it is, `alias`), and what one method does with them.
use super::super::super::bytecode::analysis::Value;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub const SELF: &str = "self";
pub const ARG: &str = "arg:";
pub const FIELD: &str = "field:";
pub const STATIC: &str = "static:";
pub const NEW: &str = "new:";
pub const LAMBDA: &str = "lambda:";
pub const SOURCE: &str = "source:";
pub const OUTER: &str = "outer:";
pub const HELD: &str = "held:";
/// An object reached through a static field (a field or a getter of a static singleton): a keyed store into it is
/// reported, any other write to it is the singleton's own business.
pub const SINGLETON: &str = "singleton:";

pub type Id = Rc<str>;
pub type Ids = BTreeSet<Id>;

pub fn id(text: impl Into<String>) -> Id {
    Rc::from(text.into())
}

#[derive(Debug, Default, PartialEq)]
pub struct Sets {
    pub taint: Ids,
    pub alias: Ids,
}

/// `Flow`: the size in slots, the request data the value carries and the objects it may be.
#[derive(Debug, Clone)]
pub struct Flow {
    pub size: u8,
    pub sets: Rc<Sets>,
}

impl PartialEq for Flow {
    fn eq(&self, other: &Flow) -> bool {
        self.size == other.size && (Rc::ptr_eq(&self.sets, &other.sets) || self.sets == other.sets)
    }
}

impl Value for Flow {
    fn size(&self) -> u8 {
        self.size
    }
}

impl Flow {
    pub fn new(size: u8, taint: Ids, alias: Ids) -> Flow {
        Flow {
            size,
            sets: Rc::new(Sets { taint, alias }),
        }
    }

    pub fn of(size: u8) -> Flow {
        Flow::new(if size == 2 { 2 } else { 1 }, Ids::new(), Ids::new())
    }

    pub fn tainted(size: u8, taint: Ids) -> Flow {
        Flow::new(size, taint, Ids::new())
    }

    pub fn taint(&self) -> &Ids {
        &self.sets.taint
    }

    pub fn alias(&self) -> &Ids {
        &self.sets.alias
    }

    pub fn merge(&self, other: &Flow) -> Flow {
        if self.size != other.size {
            return Flow::of(1);
        }
        if self == other {
            return self.clone();
        }
        let taint = self.taint().union(other.taint()).cloned().collect();
        let alias = self.alias().union(other.alias()).cloned().collect();
        Flow::new(self.size, taint, alias)
    }
}

/// `MethodFlow.Store`: a write of `values` into `targets`; `op` names it in the finding. `keys` is what the key of a
/// keyed map write (`put`, `compute`, ...) carries.
#[derive(Debug)]
pub struct Store {
    pub targets: Ids,
    pub values: Ids,
    pub keys: Ids,
    pub op: String,
}

/// `MethodFlow.Call`: a call into a project method (or a lambda made from one), with the taint and the aliases of
/// each argument over every pass of the analysis.
#[derive(Debug)]
pub struct Call {
    pub owner: String,
    pub name: String,
    pub desc: String,
    pub dispatch: bool,
    pub taint: Vec<Ids>,
    pub alias: Vec<Ids>,
}

impl Call {
    pub fn new(owner: &str, name: &str, desc: &str, dispatch: bool) -> Call {
        Call {
            owner: owner.to_string(),
            name: name.to_string(),
            desc: desc.to_string(),
            dispatch,
            taint: Vec::new(),
            alias: Vec::new(),
        }
    }

    fn add(&mut self, arguments: &[Flow]) {
        for (index, argument) in arguments.iter().enumerate() {
            if self.taint.len() <= index {
                self.taint.push(Ids::new());
                self.alias.push(Ids::new());
            }
            self.taint[index].extend(argument.taint().iter().cloned());
            self.alias[index].extend(argument.alias().iter().cloned());
        }
    }
}

/// `MethodFlow.Feed`: values handed to a call together with lambdas.
#[derive(Debug, Default)]
pub struct Feed {
    pub lambdas: Ids,
    pub values: Ids,
}

#[derive(Debug)]
pub struct MethodFlow {
    pub owner: String,
    pub name: String,
    pub desc: String,
    pub instance: bool,
    pub arguments: usize,
    pub argument_names: Vec<String>,
    pub stores: BTreeMap<String, Store>,
    pub calls: BTreeMap<usize, Call>,
    pub lambdas: BTreeMap<String, Call>,
    pub feeds: BTreeMap<usize, Feed>,
    pub sources: Ids,
    pub returns: Ids,
    pub return_sources: Ids,
    pub holds_state: Cell<bool>,
    pub sets_up: Cell<bool>,
}

impl MethodFlow {
    pub fn new(owner: &str, name: &str, desc: &str, instance: bool, argument_names: Vec<String>) -> MethodFlow {
        MethodFlow {
            owner: owner.to_string(),
            name: name.to_string(),
            desc: desc.to_string(),
            instance,
            arguments: argument_names.len(),
            argument_names,
            stores: BTreeMap::new(),
            calls: BTreeMap::new(),
            lambdas: BTreeMap::new(),
            feeds: BTreeMap::new(),
            sources: Ids::new(),
            returns: Ids::new(),
            return_sources: Ids::new(),
            holds_state: Cell::new(false),
            sets_up: Cell::new(false),
        }
    }

    pub fn key(&self) -> String {
        format!("{}.{}{}", self.owner, self.name, self.desc)
    }

    pub fn store(&mut self, key: String, op: &str, targets: &Ids, values: &Ids) {
        let store = self.stores.entry(key).or_insert_with(|| Store {
            targets: Ids::new(),
            values: Ids::new(),
            keys: Ids::new(),
            op: op.to_string(),
        });
        store.targets.extend(targets.iter().cloned());
        store.values.extend(values.iter().cloned());
    }

    pub fn keyed_by(&mut self, key: &str, keys: Ids) {
        if let Some(store) = self.stores.get_mut(key) {
            store.keys.extend(keys);
        }
    }

    pub fn call(&mut self, index: usize, call: Call, arguments: &[Flow]) {
        self.calls.entry(index).or_insert(call).add(arguments);
    }

    pub fn lambda(&mut self, id: String, call: Call, captured: &[Flow]) {
        self.lambdas.entry(id).or_insert(call).add(captured);
    }

    pub fn feed(&mut self, index: usize, lambdas: &Ids, values: &Ids) {
        let feed = self.feeds.entry(index).or_default();
        feed.lambdas.extend(lambdas.iter().cloned());
        feed.values.extend(values.iter().cloned());
    }

    /// `Summaries.calls`: the calls, then the lambdas.
    pub fn all_calls(&self) -> impl Iterator<Item = &Call> {
        self.calls.values().chain(self.lambdas.values())
    }
}

/// `Aliases.fieldOf`: what a field read or write through a value with these aliases reaches.
pub fn field_of(alias: &Ids, owner: &str, name: &str, stateful: &dyn Fn(&str) -> bool) -> Ids {
    let mut fields = Ids::new();
    let own = alias.contains(SELF);
    if own {
        fields.insert(id(format!("{FIELD}{name}")));
    }
    for found in alias {
        if let Some(outer) = found.strip_prefix(OUTER) {
            fields.insert(id(format!("{HELD}{outer}#{name}")));
        } else if !own && !found.starts_with(NEW) && !found.starts_with(LAMBDA) && stateful(owner) {
            fields.insert(id(format!("{HELD}{owner}#{name}")));
        } else if let Some(field) = found.strip_prefix(STATIC).filter(|_| !own) {
            fields.insert(id(format!("{SINGLETON}{field}")));
        } else if !own {
            fields.insert(found.clone());
        }
    }
    fields
}

/// `Aliases.held`: what a call returns, from what its callee returns.
pub fn held(returns: &Ids, values: &[Flow], instance: bool, owner: &str, stateful: &dyn Fn(&str) -> bool) -> Ids {
    let mut held = Ids::new();
    for found in returns {
        if found.starts_with(STATIC) || found.starts_with(HELD) || found.starts_with(SINGLETON) {
            held.insert(found.clone());
        } else if let Some(index) = found.strip_prefix(ARG) {
            if let Some(value) = index.parse::<usize>().ok().and_then(|index| values.get(index)) {
                held.extend(value.alias().iter().cloned());
            }
        } else if let Some(field) = found.strip_prefix(FIELD).filter(|_| instance && !values.is_empty()) {
            held.extend(field_of(values[0].alias(), owner, field, stateful));
        }
    }
    held
}

pub fn returnable(found: &str) -> bool {
    [STATIC, FIELD, HELD, SINGLETON, ARG]
        .iter()
        .any(|prefix| found.starts_with(prefix))
}

pub fn taint_of(values: &[Flow], from: usize) -> Ids {
    values
        .iter()
        .skip(from)
        .flat_map(|value| value.taint().iter().cloned())
        .collect()
}

/// `Aliases.dataOf`: the taint of the values that are no lambdas.
pub fn data_of(values: &[Flow]) -> Ids {
    let data = values
        .iter()
        .filter(|value| !value.alias().iter().any(|found| found.starts_with(LAMBDA)));
    data.flat_map(|value| value.taint().iter().cloned()).collect()
}

pub fn created(values: &[Flow]) -> Ids {
    values
        .iter()
        .flat_map(|value| value.alias().iter().filter(|found| found.starts_with(NEW)).cloned())
        .collect()
}

/// `Aliases.staticField`: the class's simple binary name (after the last `/`) and the field.
pub fn static_field(owner: &str, name: &str) -> Id {
    id(format!("{STATIC}{}.{name}", owner.rsplit('/').next().unwrap_or(owner)))
}

#[cfg(test)]
mod tests {
    use super::{Flow, Ids, field_of, held, id};

    fn ids(found: &[&str]) -> Ids {
        found.iter().map(|one| id(*one)).collect()
    }

    /// #4049: what a static singleton's field or method hands out of its own state is the singleton, not the static
    /// field: `Locator.shared.rows().put(userId, details)` still reports, through the request-derived key, while a
    /// write under a constant key is the singleton's own shared state.
    #[test]
    fn a_field_handed_out_by_a_method_of_a_static_singleton_is_the_singleton() {
        let receiver = Flow::new(1, Ids::new(), ids(&["static:Locator.shared"]));
        let plain = |_: &str| false;
        assert_eq!(
            held(
                &ids(&["field:rows"]),
                std::slice::from_ref(&receiver),
                true,
                "Store",
                &plain
            ),
            ids(&["singleton:Locator.shared"])
        );
        assert_eq!(
            field_of(receiver.alias(), "Cell", "value", &plain),
            ids(&["singleton:Locator.shared"])
        );
        let reached = Flow::new(1, Ids::new(), ids(&["singleton:Locator.shared"]));
        assert_eq!(
            field_of(reached.alias(), "Cell", "value", &plain),
            ids(&["singleton:Locator.shared"])
        );
        let own = Flow::new(1, Ids::new(), ids(&["new:4"]));
        assert_eq!(
            held(&ids(&["field:rows"]), &[own], true, "Store", &plain),
            ids(&["new:4"])
        );
    }
}
